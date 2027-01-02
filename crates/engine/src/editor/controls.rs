//! The page for keys and gamepad buttons, drawn as they are and lit while they are held, and for saved games.

use super::widgets::{
    self as w, BLUE, EMBER, Kind, LINE, ORANGE, Palette, RED, icon, look, round, tap,
};
use super::{Action as Do, Editor, Facts, Next};
use crate::controls::{
    Action, BUILT_IN, Controls, Maker, button_words, in_words, is_button, is_pad,
};
use crate::doc::Doc;
use crate::pad::Held;
use crate::save::{Slot, Store};
use egui::{
    Align2, Color32, Event, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

/// How long the new button is shown before the window goes on.
const SHOW: f64 = 0.45;
const MOST_UNDO: usize = 100;

pub struct Page {
    saves: bool,
    /// The gamepad is drawn instead of the keyboard.
    pad: bool,
    /// Whose words are on the gamepad. Without a choice, those of the one that is connected.
    maker: Option<Maker>,
    chosen: String,
    /// The action that was just made. Its name follows what players read.
    fresh: Option<String>,
    /// The list has to move so that the chosen action is seen.
    show: bool,
    wait: Option<Wait>,
    /// Keys and mouse buttons that are held.
    down: HashSet<String>,
    /// What is typed as the name of an action, while it can't be one.
    typed: Option<(String, String, String)>,
    kept: Option<Controls>,
    past: Vec<Controls>,
    future: Vec<Controls>,
    slots: Vec<Slot>,
    /// When they were read.
    read: f64,
    slot: String,
    /// The saved game that is deleted with the next press.
    sure: bool,
}

/// The next key or button belongs to this action.
struct Wait {
    action: String,
    pad: bool,
    got: Option<String>,
    since: f64,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            saves: false,
            pad: false,
            maker: None,
            chosen: "jump".into(),
            fresh: None,
            show: false,
            wait: None,
            down: HashSet::new(),
            typed: None,
            kept: None,
            past: vec![],
            future: vec![],
            slots: vec![],
            read: f64::NEG_INFINITY,
            slot: String::new(),
            sure: false,
        }
    }
}

impl Page {
    /// A key or button went down or up. True if it was waited for, so that it does nothing else.
    pub fn heard(&mut self, store: &Store, name: &str, down: bool) -> bool {
        if !down {
            self.down.remove(name);
            return false;
        }
        if !is_pad(name) {
            self.down.insert(name.into());
        }
        let Some(wait) = &mut self.wait else {
            return false;
        };
        if wait.got.is_some() {
            return true;
        }
        if name == "escape" {
            self.wait = None;
        } else if is_pad(name) == wait.pad && is_button(name) {
            let action = wait.action.clone();
            wait.got = Some(name.into());
            let _ = give(store, &action, name);
        }
        true
    }
    pub fn let_go(&mut self) {
        self.down.clear();
        self.wait = None;
    }

    /// Everything that was changed since the last time is one step back, and goes into the file.
    pub fn settle(&mut self, store: &Store, doc: &Doc) -> Result<(), String> {
        let now = store.usual();
        match &mut self.kept {
            None => self.kept = Some(now),
            Some(k) if *k != now => {
                self.past.push(std::mem::replace(k, now));
                self.future.clear();
                if self.past.len() > MOST_UNDO {
                    self.past.remove(0);
                }
                return store.usual().save(&doc.root);
            }
            _ => {}
        }
        Ok(())
    }
    fn step(&mut self, store: &Store, doc: &Doc, back: bool) -> Result<(), String> {
        self.settle(store, doc)?;
        let (from, to) = if back {
            (&mut self.past, &mut self.future)
        } else {
            (&mut self.future, &mut self.past)
        };
        let (Some(new), Some(k)) = (from.pop(), &mut self.kept) else {
            return Ok(());
        };
        // Another name may come back for the chosen action.
        let at = k
            .actions
            .iter()
            .position(|a| a.name == self.chosen)
            .unwrap_or(0)
            .min(new.actions.len().saturating_sub(1));
        if let (None, Some(a)) = (new.find(&self.chosen), new.actions.get(at)) {
            self.chosen = a.name.clone();
        }
        (self.fresh, self.typed) = (None, None);
        to.push(std::mem::replace(k, new.clone()));
        set(store, new)?;
        store.usual().save(&doc.root)
    }
}

/// Another list for the game. Where it changes, it also counts for the person who tries the game out.
fn set(store: &Store, new: Controls) -> Result<(), String> {
    let (old, new) = (store.usual(), new.checked()?);
    new.actions
        .iter()
        .filter(|a| old.find(&a.name) != Some(a))
        .for_each(|a| store.forget_buttons(&a.name));
    store.set_usual(new);
    Ok(())
}
fn change(store: &Store, action: &str, with: impl FnOnce(&mut Action)) -> Result<(), String> {
    let mut all = store.usual();
    with(all.find_mut(action).ok_or("this action is gone")?);
    set(store, all)
}
fn list(a: &mut Action, pad: bool) -> &mut Vec<String> {
    if pad { &mut a.pad } else { &mut a.keys }
}
fn give(store: &Store, action: &str, button: &str) -> Result<(), String> {
    change(store, action, |a| {
        let l = list(a, is_pad(button));
        if !l.iter().any(|b| b == button) {
            l.push(button.into());
        }
    })
}
/// Give a button to an action, or take it away.
fn toggle(store: &Store, action: &str, button: &str) -> Result<(), String> {
    change(store, action, |a| {
        let l = list(a, is_pad(button));
        match l.iter().position(|b| b == button) {
            Some(i) => drop(l.remove(i)),
            None => l.push(button.into()),
        }
    })
}
/// "Open map!" to "open_map".
fn plain(label: &str) -> String {
    let t: String = label
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    t.split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
        .chars()
        .take(40)
        .collect()
}
/// A name that no other action has, and that isn't the name of a key.
fn free(all: &Controls, wish: &str) -> String {
    let wish = if wish.is_empty() { "action" } else { wish };
    let taken = |n: &str| all.find(n).is_some() || is_button(n) || is_pad(n);
    if !taken(wish) {
        return wish.into();
    }
    (2..)
        .map(|n| format!("{wish}_{n}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}
/// What does something with this button, in words.
fn users(all: &Controls, button: &str) -> Vec<String> {
    all.actions
        .iter()
        .filter(|a| a.buttons(is_pad(button)).iter().any(|b| b == button))
        .map(|a| a.label.clone())
        .collect()
}
/// What is written on a key, as short as on the key itself.
fn cap(name: &str, maker: Maker) -> String {
    match name {
        "backspace" => "Back".into(),
        "delete" => "Del".into(),
        "insert" => "Ins".into(),
        "pageup" => "PgUp".into(),
        "pagedown" => "PgDn".into(),
        "capslock" => "Caps".into(),
        "printscreen" => "Prt".into(),
        "scrolllock" => "Scr".into(),
        "pause" => "Brk".into(),
        "up" | "down" | "left" | "right" => in_words(name),
        "mouse1" => "Left click".into(),
        "mouse2" => "Right click".into(),
        "mouse3" => "Wheel".into(),
        "mouse4" => "Mouse back".into(),
        "mouse5" => "Mouse next".into(),
        "pad_ls" => if maker == Maker::PlayStation {
            "L3"
        } else {
            "LS"
        }
        .into(),
        "pad_rs" => if maker == Maker::PlayStation {
            "R3"
        } else {
            "RS"
        }
        .into(),
        _ => match name.strip_prefix("pad_").and_then(|n| n.split_once('_')) {
            Some(("ls", d)) => format!("L {d}"),
            Some(("rs", d)) => format!("R {d}"),
            _ => button_words(name, maker),
        },
    }
}

/// Keys from the left to the right with their width. Nothing stands for a gap.
type Keys = &'static [(&'static str, f32)];
const KEYS: [Keys; 6] = [
    &[
        ("escape", 1.0),
        ("", 0.8),
        ("f1", 1.0),
        ("f2", 1.0),
        ("f3", 1.0),
        ("f4", 1.0),
        ("", 0.6),
        ("f5", 1.0),
        ("f6", 1.0),
        ("f7", 1.0),
        ("f8", 1.0),
        ("", 0.6),
        ("f9", 1.0),
        ("f10", 1.0),
        ("f11", 1.0),
        ("f12", 1.0),
        ("", 0.4),
        ("printscreen", 1.0),
        ("scrolllock", 1.0),
        ("pause", 1.0),
    ],
    &[
        ("backquote", 1.0),
        ("1", 1.0),
        ("2", 1.0),
        ("3", 1.0),
        ("4", 1.0),
        ("5", 1.0),
        ("6", 1.0),
        ("7", 1.0),
        ("8", 1.0),
        ("9", 1.0),
        ("0", 1.0),
        ("minus", 1.0),
        ("equal", 1.0),
        ("backspace", 2.0),
        ("", 0.4),
        ("insert", 1.0),
        ("home", 1.0),
        ("pageup", 1.0),
    ],
    &[
        ("tab", 1.5),
        ("q", 1.0),
        ("w", 1.0),
        ("e", 1.0),
        ("r", 1.0),
        ("t", 1.0),
        ("y", 1.0),
        ("u", 1.0),
        ("i", 1.0),
        ("o", 1.0),
        ("p", 1.0),
        ("bracketleft", 1.0),
        ("bracketright", 1.0),
        ("backslash", 1.5),
        ("", 0.4),
        ("delete", 1.0),
        ("end", 1.0),
        ("pagedown", 1.0),
    ],
    &[
        ("capslock", 1.75),
        ("a", 1.0),
        ("s", 1.0),
        ("d", 1.0),
        ("f", 1.0),
        ("g", 1.0),
        ("h", 1.0),
        ("j", 1.0),
        ("k", 1.0),
        ("l", 1.0),
        ("semicolon", 1.0),
        ("quote", 1.0),
        ("enter", 2.25),
    ],
    &[
        ("shift", 2.25),
        ("z", 1.0),
        ("x", 1.0),
        ("c", 1.0),
        ("v", 1.0),
        ("b", 1.0),
        ("n", 1.0),
        ("m", 1.0),
        ("comma", 1.0),
        ("period", 1.0),
        ("slash", 1.0),
        ("shift", 2.75),
        ("", 1.4),
        ("up", 1.0),
    ],
    &[
        ("ctrl", 1.5),
        ("", 1.25),
        ("alt", 1.25),
        ("space", 6.25),
        ("alt", 1.25),
        ("", 0.75),
        ("contextmenu", 1.25),
        ("ctrl", 1.5),
        ("", 0.4),
        ("left", 1.0),
        ("down", 1.0),
        ("right", 1.0),
    ],
];
/// Keys, a gap, and the mouse.
const WIDE: f32 = 18.4 + 0.7 + 3.6;

/// Beside the picture of the gamepad, from the top.
const SIDES: [[&str; 12]; 2] = [
    [
        "pad_lt",
        "pad_lb",
        "pad_back",
        "pad_ls_up",
        "pad_ls_left",
        "pad_ls_right",
        "pad_ls_down",
        "pad_ls",
        "pad_up",
        "pad_left",
        "pad_right",
        "pad_down",
    ],
    [
        "pad_rt",
        "pad_rb",
        "pad_start",
        "pad_y",
        "pad_x",
        "pad_b",
        "pad_a",
        "pad_rs_up",
        "pad_rs_left",
        "pad_rs_right",
        "pad_rs_down",
        "pad_rs",
    ],
];

/// How a key or button looks now.
struct Mood {
    fill: Color32,
    ink: Color32,
}
/// A key that does something, white written on it.
fn key_color(c: &Palette) -> Color32 {
    if c.dark { c.dots } else { c.tile }
}
fn mood(c: &Palette, used: bool, chosen: bool, held: bool, lit: f32) -> Mood {
    let (fill, ink) = match (chosen, used) {
        (true, _) => (ORANGE, EMBER),
        (_, true) => (key_color(c), Color32::WHITE),
        _ => (c.fill, c.muted),
    };
    let fill = if held {
        look::mix(fill, BLUE, 0.85)
    } else {
        fill
    };
    Mood {
        fill: look::mix(
            fill,
            if chosen || used {
                Color32::WHITE
            } else {
                c.ink
            },
            lit * 0.14,
        ),
        ink: if held { Color32::WHITE } else { ink },
    }
}

/// What the pictures of the devices need to know.
struct Sheet<'a> {
    all: &'a Controls,
    chosen: &'a str,
    down: &'a HashSet<String>,
    held: &'a Held,
    maker: Maker,
}
impl Sheet<'_> {
    fn mine(&self, b: &str) -> bool {
        self.all
            .find(self.chosen)
            .is_some_and(|a| a.buttons(is_pad(b)).iter().any(|x| x == b))
    }
    fn is_held(&self, b: &str) -> bool {
        self.down.contains(b) || self.held.buttons.contains(b) || self.amount(b) > 0.5
    }
    /// How far a trigger or stick is pushed in this direction.
    fn amount(&self, b: &str) -> f32 {
        let [l, r] = self.held.sticks;
        match b {
            "pad_lt" => self.held.triggers[0],
            "pad_rt" => self.held.triggers[1],
            "pad_ls_up" => l.y,
            "pad_ls_down" => -l.y,
            "pad_ls_left" => -l.x,
            "pad_ls_right" => l.x,
            "pad_rs_up" => r.y,
            "pad_rs_down" => -r.y,
            "pad_rs_left" => -r.x,
            "pad_rs_right" => r.x,
            _ => 0.0,
        }
    }
    /// A place that can be pressed for this button. Gives back its look and whether it was.
    fn press(&self, ui: &Ui, c: &Palette, b: &str, id: &str, r: Rect) -> (Mood, bool) {
        let a = tap(ui, id, r);
        let lit = look::lit(ui, &a);
        let who = users(self.all, b);
        let m = mood(c, !who.is_empty(), self.mine(b), self.is_held(b), lit);
        let clicked = a.clicked();
        look::focus(ui.painter(), &a, r, 7.0);
        a.on_hover_ui(|ui| {
            w::tip(
                ui,
                c,
                &format!(
                    "{}   {}",
                    button_words(b, self.maker),
                    if who.is_empty() {
                        "free".into()
                    } else {
                        who.join(", ")
                    }
                ),
            )
        });
        (m, clicked)
    }
}

impl Editor {
    pub(super) fn controls_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        facts: &Facts,
        actions: &mut Vec<Do>,
    ) {
        let (c, store) = (self.colours, facts.store);
        let page = &mut self.controls;
        // Sticks and triggers only count from the middle on.
        if page.wait.as_ref().is_some_and(|w| w.pad && w.got.is_none()) {
            let none = HashSet::new();
            let all = Controls::default();
            let sheet = Sheet {
                all: &all,
                chosen: "",
                down: &none,
                held: facts.pad,
                maker: Maker::Xbox,
            };
            if let Some(b) = crate::controls::PAD
                .iter()
                .map(|p| p.0)
                .find(|b| sheet.amount(b) > 0.6)
            {
                page.heard(store, b, true);
            }
        }
        // While a key is waited for, it does nothing else here.
        if page.wait.is_some() {
            ui.ctx().input_mut(|i| {
                i.events
                    .retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)))
            });
        }
        let mut done = Ok(());
        if page.wait.is_none() && !ui.ctx().egui_wants_keyboard_input() {
            use egui::{Key, Modifiers as M};
            let hit = |m: M, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
            if hit(M::COMMAND | M::SHIFT, Key::Z) || hit(M::COMMAND, Key::Y) {
                done = page.step(store, doc, false);
            } else if hit(M::COMMAND, Key::Z) {
                done = page.step(store, doc, true);
            }
        }
        page.steps(
            ui,
            &c,
            pos2(head.right(), head.center().y),
            store,
            doc,
            &mut done,
        );

        let wide = (body.width() * 0.37).clamp(330.0, 500.0);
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
                &mut page.saves,
                &[(false, "Buttons"), (true, "Saved games")],
            );
        });
        if page.saves {
            page.games(ui, &c, inside, store, doc, self.time);
            page.game(
                ui,
                &c,
                right,
                store,
                doc,
                facts.ready,
                self.time,
                actions,
                &mut done,
            );
        } else {
            page.actions(ui, &c, inside, store, &mut done);
            let all = store.usual();
            if all.find(&page.chosen).is_none() {
                page.chosen = all.actions[0].name.clone();
            }
            let high = (right.width() * 0.33 + 84.0)
                .clamp(300.0, 400.0)
                .max(if page.pad { 396.0 } else { 0.0 })
                .min(right.height() * 0.62);
            let picture = Rect::from_min_size(right.min, vec2(right.width(), high));
            page.device(ui, &c, picture, store, facts, &mut done);
            let rest = Rect::from_min_max(pos2(right.left(), picture.bottom() + 14.0), right.max);
            page.details(ui, &c, rest, store, self.time, &mut done);
        }
        page.ask(ui, &c, store, facts, self.time);
        // A new button, a whole pull of a slider or a whole name is one step.
        if !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            done = done.and(page.settle(store, doc));
        }
        if let Err(e) = done {
            actions.push(Do::Note(in_words(&e)));
        }
        // A gamepad moves without telling the window.
        let soon = if facts.pad.name.is_some() || page.wait.is_some() {
            16
        } else {
            500
        };
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(soon));
    }
}

impl Page {
    fn steps(
        &mut self,
        ui: &Ui,
        c: &Palette,
        right: Pos2,
        store: &Store,
        doc: &Doc,
        done: &mut Result<(), String>,
    ) {
        let r = Rect::from_min_max(
            pos2(right.x - 92.0, right.y - 23.0),
            pos2(right.x, right.y + 23.0),
        );
        ui.painter().rect_filled(r, round(23.0), c.panel);
        for (i, name, keys, path, back) in [
            (0.0, "Undo", "Ctrl Z", icon::UNDO, true),
            (1.0, "Redo", "Ctrl Y", icon::REDO, false),
        ] {
            let can = !if back { &self.past } else { &self.future }.is_empty();
            if w::tool_if(
                ui,
                c,
                pos2(r.left() + 25.0 + i * 42.0, r.center().y),
                name,
                keys,
                path,
                can,
            ) {
                *done = self.step(store, doc, back);
            }
        }
    }

    /// Everything that a player can do, with its buttons.
    fn actions(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        store: &Store,
        done: &mut Result<(), String>,
    ) {
        let all = store.usual();
        let own = store.has_own_buttons();
        let foot = if own { 132.0 } else { 54.0 };
        let maker = self.maker.unwrap_or_default();
        w::column(
            ui,
            "actions",
            Rect::from_min_max(r.min, r.max - vec2(0.0, foot)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for a in &all.actions {
                    let (q, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
                    let on = a.name == self.chosen;
                    if on && std::mem::take(&mut self.show) {
                        ui.scroll_to_rect(q, None);
                    }
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let t = tap(ui, &format!("action {}", a.name), q);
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
                    // The buttons stand at the right, as many as there is room for.
                    let mut x = q.right() - 10.0;
                    for b in a.keys.iter().take(2).chain(a.pad.iter().take(1)).rev() {
                        let g = look::galley(
                            p,
                            &cap(b, maker),
                            12.5,
                            550.0,
                            if is_pad(b) { c.ink } else { Color32::WHITE },
                            f32::INFINITY,
                        );
                        let k = Rect::from_min_max(
                            pos2(x - (g.size().x + 16.0).max(26.0), q.center().y - 13.0),
                            pos2(x, q.center().y + 13.0),
                        );
                        if k.left() < q.left() + 130.0 {
                            break;
                        }
                        if is_pad(b) {
                            p.rect_stroke(
                                k,
                                round(13.0),
                                Stroke::new(1.5, c.muted),
                                StrokeKind::Inside,
                            );
                        } else {
                            p.rect_filled(k, round(7.0), key_color(c));
                        }
                        p.galley(k.center() - g.size() * 0.5, g, c.ink);
                        x = k.left() - 5.0;
                    }
                    if a.keys.is_empty() && a.pad.is_empty() {
                        x = look::text(
                            p,
                            pos2(x, q.center().y),
                            Align2::RIGHT_CENTER,
                            "no button",
                            12.5,
                            450.0,
                            c.muted,
                        )
                        .left();
                    }
                    let width = x - q.left() - 20.0;
                    look::short(
                        p,
                        pos2(q.left() + 12.0, q.center().y - 8.5),
                        &a.label,
                        14.5,
                        if on { 650.0 } else { 550.0 },
                        c.ink,
                        width,
                    );
                    look::short(
                        p,
                        pos2(q.left() + 12.0, q.center().y + 10.5),
                        &a.name,
                        12.0,
                        400.0,
                        c.muted,
                        width,
                    );
                    look::focus(p, &t, q, 14.0);
                    if t.clicked() {
                        self.chosen = a.name.clone();
                        (self.fresh, self.typed) = (None, None);
                    }
                }
            },
        );
        let low = Rect::from_min_max(
            pos2(r.left(), r.bottom() - foot + 8.0),
            r.max - vec2(4.0, 0.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(low).id_salt("below"), |ui| {
            w::calm_style(ui);
            if own {
                w::about(ui, c, "While playing, you gave some actions other buttons. They are only yours and not part of the game.");
                if w::small(ui, c, "Use the game's again", "").clicked() {
                    store.reset_controls();
                }
            }
            if w::wide(ui, c, "Add an action", Some(icon::PLUS), Kind::Main) {
                let (mut new, name) = (all.clone(), free(&all, "new_action"));
                new.actions.push(Action { name: name.clone(), label: in_words(&name), ..Default::default() });
                *done = set(store, new);
                if done.is_ok() {
                    self.chosen = name.clone();
                    (self.fresh, self.typed, self.show) = (Some(name), None, true);
                }
            }
        });
    }

    /// The keyboard and mouse, or the gamepad.
    fn device(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        store: &Store,
        facts: &Facts,
        done: &mut Result<(), String>,
    ) {
        w::float(ui, c, r, 24.0);
        let maker = self.maker.unwrap_or(facts.pad.maker);
        let wide = (r.width() - 32.0).min(330.0);
        let tabs = Rect::from_min_size(r.min + vec2(16.0, 12.0), vec2(wide, 40.0));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(tabs).id_salt("device"),
            |ui| {
                w::choice(
                    ui,
                    c,
                    "",
                    &mut self.pad,
                    &[(false, "Keyboard and mouse"), (true, "Gamepad")],
                );
            },
        );
        let all = store.usual();
        let label = all.find(&self.chosen).map_or("", |a| &a.label).to_string();
        let more = Rect::from_min_max(
            pos2(tabs.right() + 16.0, tabs.top()),
            pos2(r.right() - 16.0, tabs.bottom()),
        );
        if self.pad && more.width() > 292.0 {
            let at = Rect::from_min_max(pos2(more.right() - 292.0, more.top()), more.max);
            let mut m = maker;
            ui.scope_builder(egui::UiBuilder::new().max_rect(at).id_salt("maker"), |ui| {
                if w::choice(
                    ui,
                    c,
                    "",
                    &mut m,
                    &[
                        (Maker::Xbox, "Xbox"),
                        (Maker::PlayStation, "PlayStation"),
                        (Maker::Nintendo, "Nintendo"),
                    ],
                ) {
                    self.maker = Some(m);
                }
            });
        } else if more.width() > 200.0 {
            let words = format!("Click a key here to give it to {label}");
            look::lines(
                ui.painter(),
                pos2(more.right(), more.center().y),
                Align2::RIGHT_CENTER,
                &words,
                13.0,
                430.0,
                c.muted,
                more.width(),
            );
        }
        let sheet = Sheet {
            all: &all,
            chosen: &self.chosen,
            down: &self.down,
            held: facts.pad,
            maker,
        };
        let place = Rect::from_min_max(
            pos2(r.left() + 16.0, tabs.bottom() + 14.0),
            r.max - vec2(16.0, 14.0),
        );
        let pressed = if self.pad {
            gamepad(ui, c, place, &sheet)
        } else {
            keyboard(ui, c, place, &sheet)
        };
        if let Some(b) = pressed {
            *done = toggle(store, &self.chosen, b);
        }
    }

    /// The chosen action, and how sticks behave.
    fn details(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        store: &Store,
        time: f64,
        done: &mut Result<(), String>,
    ) {
        w::float(ui, c, r, 24.0);
        let all = store.usual();
        let Some(a) = all.find(&self.chosen).cloned() else {
            return;
        };
        let inner = r.shrink2(vec2(16.0, 14.0));
        let side = (inner.width() * 0.36).clamp(220.0, 300.0);
        let (one, two) = (
            Rect::from_min_max(inner.min, pos2(inner.right() - side - 24.0, inner.bottom())),
            Rect::from_min_max(pos2(inner.right() - side, inner.top()), inner.max),
        );
        let maker = self.maker.unwrap_or_default();
        let built_in = all
            .actions
            .iter()
            .position(|b| b.name == a.name)
            .is_some_and(|i| i < BUILT_IN);
        w::column(ui, "action", one, |ui| {
            let half = |ui: &mut Ui, height: f32| {
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                let middle = q.left() + q.width() * 0.55;
                (
                    Rect::from_min_max(q.min, pos2(middle - 5.0, q.bottom())),
                    Rect::from_min_max(pos2(middle + 5.0, q.top()), q.max),
                )
            };
            let (x, y) = half(ui, 18.0);
            for (q, words) in [(x, "What players read"), (y, "Name in scripts")] {
                look::text(
                    ui.painter(),
                    pos2(q.left() + 2.0, q.center().y),
                    Align2::LEFT_CENTER,
                    words,
                    13.0,
                    450.0,
                    c.muted,
                );
            }
            let (x, y) = half(ui, LINE);
            let typed = self.typed.clone().filter(|t| t.0 == a.name);
            let (mut label, mut name) =
                typed.map_or((a.label.clone(), a.name.clone()), |t| (t.1, t.2));
            let before = (label.clone(), name.clone());
            w::field(ui, c, x, &mut label, "Open map", None);
            if built_in {
                ui.painter().rect_stroke(
                    y,
                    round(12.0),
                    Stroke::new(1.0, c.dots),
                    StrokeKind::Inside,
                );
                look::short(
                    ui.painter(),
                    pos2(y.left() + 12.0, y.center().y),
                    &name,
                    14.0,
                    500.0,
                    c.muted,
                    y.width() - 40.0,
                );
                look::icon(
                    ui.painter(),
                    icon::LOCK,
                    pos2(y.right() - 18.0, y.center().y),
                    14.0,
                    1.8,
                    c.muted,
                );
            } else {
                w::field(ui, c, y, &mut name, "open_map", None);
            }
            let mut wrong = None;
            if (&label, &name) != (&before.0, &before.1) || self.typed.is_some() {
                // The name of a new action follows its words until somebody gives it another.
                if self.fresh.as_ref() == Some(&a.name) && label != before.0 && name == before.1 {
                    let mut others = all.clone();
                    others.actions.retain(|b| b.name != a.name);
                    name = free(&others, &plain(&label));
                } else if name != before.1 {
                    self.fresh = None;
                }
                let result = if label.trim().is_empty() {
                    Err("players need something to read".into())
                } else {
                    change(store, &a.name, |x| {
                        (x.label, x.name) = (label.clone(), name.clone())
                    })
                };
                match result {
                    Ok(()) => {
                        if self.fresh.is_some() {
                            self.fresh = Some(name.clone());
                        }
                        // A space at the end is on its way to the next word.
                        self.typed = None;
                        self.chosen = name.clone();
                    }
                    Err(e) => {
                        wrong = Some(e);
                        self.typed = Some((a.name.clone(), label, name));
                    }
                }
            }
            if let Some(e) = wrong {
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
                look::short(
                    ui.painter(),
                    pos2(q.left() + 2.0, q.center().y),
                    &in_words(&e.replace('_', "\u{1}")).replace('\u{1}', "_"),
                    13.0,
                    500.0,
                    RED,
                    q.width(),
                );
            }
            for (pad, words, more) in [
                (false, "Keys and mouse", "Press a key"),
                (true, "Gamepad", "Press a button"),
            ] {
                w::label(ui, c, words);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for b in a.buttons(pad) {
                        if button_chip(ui, c, b, maker) {
                            *done = toggle(store, &a.name, b);
                        }
                    }
                    if w::small(
                        ui,
                        c,
                        more,
                        if pad {
                            "Then press it on the gamepad"
                        } else {
                            "Then press it on the keyboard, or click with the mouse"
                        },
                    )
                    .clicked()
                    {
                        if let Some(f) = ui.memory(|m| m.focused()) {
                            ui.memory_mut(|m| m.surrender_focus(f));
                        }
                        (self.pad, self.wait) = (
                            pad,
                            Some(Wait {
                                action: a.name.clone(),
                                pad,
                                got: None,
                                since: time,
                            }),
                        );
                    }
                });
            }
            let shared: Vec<String> = a
                .keys
                .iter()
                .chain(&a.pad)
                .filter_map(|b| {
                    let others: Vec<String> = all
                        .actions
                        .iter()
                        .filter(|o| o.name != a.name && o.buttons(is_pad(b)).contains(b))
                        .map(|o| o.label.clone())
                        .collect();
                    (!others.is_empty()).then(|| {
                        format!(
                            "{} also does: {}.",
                            button_words(b, maker),
                            others.join(", ")
                        )
                    })
                })
                .collect();
            ui.add_space(4.0);
            if !shared.is_empty() {
                w::about(ui, c, &shared.join(" "));
            }
            w::about(
                ui,
                c,
                &if built_in {
                    "The engine itself uses this action, so it stays. Without buttons it does nothing.".to_string()
                } else {
                    format!(
                        "Scripts ask for it with input.pressed(\"{0}\"), and input.label(\"{0}\") tells what to press.",
                        a.name
                    )
                },
            );
            if !built_in && w::small(ui, c, "Remove this action", "Ctrl Z brings it back").clicked()
            {
                let mut new = all.clone();
                new.actions.retain(|b| b.name != a.name);
                *done = set(store, new);
                (self.fresh, self.typed) = (None, None);
            }
        });
        ui.painter().vline(
            two.left() - 12.0,
            two.y_range(),
            Stroke::new(1.0, c.dots.gamma_multiply(0.6)),
        );
        w::column(ui, "sticks", two, |ui| {
            w::title(ui, c, "Sticks");
            let (mut new, usual) = (all.clone(), Controls::default());
            let a = w::slider(
                ui,
                c,
                "Turning",
                "How fast the view turns when the right stick is pushed all the way",
                &mut new.stick_turn,
                (20.0, 720.0),
                "°/s",
                Some(usual.stick_turn),
            );
            let b = w::slider(
                ui,
                c,
                "Dead zone",
                "How far a stick moves before it counts. Old ones don't rest quite in the middle",
                &mut new.dead_zone,
                (0.0, 0.5),
                "",
                Some(usual.dead_zone),
            );
            if a || b {
                *done = set(store, new);
            }
            w::about(
                ui,
                c,
                "Every player can change their own buttons in your game. That is kept with their saved games and never changes this list.",
            );
        });
    }

    /// Over everything else while a key or button is waited for.
    fn ask(&mut self, ui: &mut Ui, c: &Palette, store: &Store, facts: &Facts, time: f64) {
        let Some(wait) = &mut self.wait else { return };
        if wait.got.is_none() {
            wait.since = time;
        } else if time - wait.since > SHOW && !ui.ctx().input(|i| i.pointer.any_down()) {
            self.wait = None;
            return;
        }
        let maker = self.maker.unwrap_or(facts.pad.maker);
        let label = store
            .usual()
            .find(&wait.action)
            .map_or(String::new(), |a| a.label.clone());
        let missing = wait.pad && facts.pad.name.is_none();
        let (words, about) = match &wait.got {
            Some(b) => (button_words(b, maker), format!("Now does: {label}")),
            None if missing => (
                "Connect a gamepad".into(),
                "Or press Esc, and choose the button in the picture.".into(),
            ),
            None if wait.pad => (
                format!("Press a button for {label}"),
                "A stick or a trigger works too. Esc leaves it as it was.".into(),
            ),
            None => (
                format!("Press a key for {label}"),
                "Or click with the mouse. Esc leaves it as it was.".into(),
            ),
        };
        let all = ui.ctx().content_rect();
        let layer = egui::LayerId::new(Order::Tooltip, ui.scope_id().with("wait"));
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(all), |ui| {
            let p = ui.painter().clone();
            ui.interact(all, ui.scope_id().with("behind"), Sense::click_and_drag());
            p.rect_filled(
                all,
                0.0,
                Color32::from_black_alpha(if c.dark { 150 } else { 90 }),
            );
            let r = Rect::from_center_size(all.center(), vec2(460.0, 210.0));
            look::shadow(&p, c, r, 32.0, 30, 80, 0.3);
            p.rect_filled(r, round(32.0), c.panel);
            let at = r.center_top() + vec2(0.0, 62.0);
            let beat = if wait.got.is_some() {
                1.0
            } else {
                0.5 + 0.5 * (time * 4.0).sin() as f32
            };
            look::glow(&p, at, 74.0, ORANGE, 0.35 * beat);
            p.rect_filled(
                Rect::from_center_size(at, Vec2::splat(60.0)),
                round(18.0),
                if wait.got.is_some() { ORANGE } else { c.tile },
            );
            look::icon(
                &p,
                if wait.got.is_some() {
                    icon::CHECK
                } else if wait.pad {
                    icon::GAMES
                } else {
                    icon::KEYS
                },
                at,
                28.0,
                2.0,
                if wait.got.is_some() {
                    EMBER
                } else {
                    Color32::WHITE
                },
            );
            look::text(
                &p,
                pos2(r.center().x, r.top() + 126.0),
                Align2::CENTER_CENTER,
                &words,
                21.0,
                600.0,
                c.ink,
            );
            look::text(
                &p,
                pos2(r.center().x, r.top() + 158.0),
                Align2::CENTER_CENTER,
                &about,
                14.5,
                420.0,
                c.muted,
            );
        });
    }

    // Saved games

    fn games(&mut self, ui: &mut Ui, c: &Palette, r: Rect, store: &Store, doc: &Doc, time: f64) {
        if time - self.read > 1.0 || time < self.read {
            (self.slots, self.read) = (store.list(), time);
        }
        if !self.slots.iter().any(|s| s.slot == self.slot) {
            (self.slot, self.sure) = (
                self.slots.first().map_or(String::new(), |s| s.slot.clone()),
                false,
            );
        }
        w::column(ui, "games", r, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if self.slots.is_empty() {
                w::title(ui, c, "No saved games yet");
                w::about(
                    ui,
                    c,
                    "They appear here when a game saves while you play it in the program.",
                );
                ui.add_space(8.0);
                w::about(
                    ui,
                    c,
                    "The quickest way to get there is the ready-made script checkpoint, with saves switched on in its data. Your own scripts save with save.write(\"slot1\"). Or ask AI: Let players save at every campfire.",
                );
            }
            for s in &self.slots {
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
                let on = s.slot == self.slot;
                let t = tap(ui, &format!("saved {}", s.slot), q);
                let p = ui.painter();
                p.rect_filled(
                    q,
                    round(16.0),
                    if on {
                        ORANGE.gamma_multiply(0.18)
                    } else {
                        c.fill.gamma_multiply(look::lit(ui, &t))
                    },
                );
                let tile = Rect::from_min_size(q.min + vec2(9.0, 9.0), Vec2::splat(40.0));
                look::tile(
                    p,
                    c,
                    tile,
                    if s.broken { icon::CLOSE } else { icon::SAVE },
                    Color32::WHITE,
                );
                let when = look::text(
                    p,
                    pos2(q.right() - 12.0, q.center().y),
                    Align2::RIGHT_CENTER,
                    &ago(s.time),
                    12.5,
                    450.0,
                    c.muted,
                );
                let width = when.left() - tile.right() - 20.0;
                look::short(
                    p,
                    pos2(tile.right() + 11.0, q.center().y - 9.0),
                    title(s),
                    14.5,
                    600.0,
                    c.ink,
                    width,
                );
                let here = if s.broken {
                    "can't be read".into()
                } else {
                    format!("{}, {}", w::spoken(&s.scene), long(s.played))
                };
                look::short(
                    p,
                    pos2(tile.right() + 11.0, q.center().y + 10.0),
                    &here,
                    12.5,
                    400.0,
                    if s.broken { RED } else { c.muted },
                    width,
                );
                look::focus(p, &t, q, 16.0);
                if t.clicked() {
                    (self.slot, self.sure) = (s.slot.clone(), false);
                }
            }
            let _ = doc;
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn game(
        &mut self,
        ui: &mut Ui,
        c: &Palette,
        r: Rect,
        store: &Store,
        doc: &mut Doc,
        ready: bool,
        time: f64,
        actions: &mut Vec<Do>,
        done: &mut Result<(), String>,
    ) {
        let slot = self.slots.iter().find(|s| s.slot == self.slot).cloned();
        let high = if slot.is_some() { 196.0 } else { 0.0 };
        if let Some(s) = slot {
            let q = Rect::from_min_size(r.min, vec2(r.width(), high));
            let p = w::float(ui, c, q, 24.0);
            look::short(
                &p,
                q.min + vec2(24.0, 36.0),
                title(&s),
                26.0,
                650.0,
                c.ink,
                q.width() - 48.0,
            );
            let about = if s.broken {
                "This saved game can't be read. It may come from a newer version.".into()
            } else {
                format!(
                    "In {}, after {} of playing. Saved {}.",
                    w::spoken(&s.scene),
                    long(s.played),
                    ago(s.time)
                )
            };
            look::short(
                &p,
                q.min + vec2(24.0, 68.0),
                &about,
                15.0,
                430.0,
                c.muted,
                q.width() - 48.0,
            );
            look::short(
                &p,
                q.min + vec2(24.0, 94.0),
                &format!("Scripts call it \"{}\".", s.slot),
                13.5,
                430.0,
                c.muted,
                q.width() - 48.0,
            );
            let y = q.bottom() - 68.0;
            let mut x = q.left() + 22.0;
            if !s.broken && ready {
                let (a, k) = look::pill(
                    ui,
                    c,
                    pos2(x, y),
                    false,
                    46.0,
                    Kind::Hot,
                    Some(icon::PLAY),
                    "Play from here",
                );
                x = k.right() + 10.0;
                let next = Next::Saved(s.slot.clone());
                if a.clicked() && (s.scene == doc.file || !doc.unsaved()) {
                    actions.push(Do::Do(next));
                } else if a.clicked() {
                    actions.push(Do::AskFirst(next));
                }
            }
            let words = if self.sure {
                "Delete it for good"
            } else {
                "Delete"
            };
            if look::pill(
                ui,
                c,
                pos2(x, y),
                false,
                46.0,
                Kind::Plain,
                Some(icon::TRASH),
                words,
            )
            .0
            .clicked()
            {
                if self.sure {
                    *done = store.delete(&s.slot).map(drop);
                    self.read = f64::NEG_INFINITY;
                }
                self.sure = !self.sure;
            }
        }
        let top = if high > 0.0 { high + 14.0 } else { 0.0 };
        let q = Rect::from_min_max(r.min + vec2(0.0, top), r.max);
        w::float(ui, c, q, 24.0);
        let inner = Rect::from_min_size(
            q.min + vec2(24.0, 20.0),
            vec2((q.width() - 48.0).min(460.0), q.height() - 34.0),
        );
        w::column(ui, "taste", inner, |ui| {
            w::title(ui, c, "Your settings as a player");
            w::about(
                ui,
                c,
                "For trying this game out. Each player of your game has their own, and a script or a menu can change them.",
            );
            ui.add_space(6.0);
            let t = store.taste();
            for (name, key, hint, now, most) in [
                (
                    "Volume",
                    "volume",
                    "Everything that can be heard",
                    t.volume,
                    2.0,
                ),
                (
                    "Music",
                    "music_volume",
                    "Only the music",
                    t.music_volume,
                    2.0,
                ),
                (
                    "Mouse",
                    "mouse_speed",
                    "How fast the mouse turns the view",
                    t.mouse_speed,
                    4.0,
                ),
                (
                    "Stick",
                    "stick_speed",
                    "How fast the right stick turns the view",
                    t.stick_speed,
                    4.0,
                ),
                (
                    "Rumble",
                    "rumble",
                    "How strongly the gamepad shakes",
                    t.rumble,
                    1.0,
                ),
            ] {
                let mut v = now;
                if w::slider(ui, c, name, hint, &mut v, (0.0, most), "x", Some(1.0)) {
                    store.set_setting(
                        key,
                        if v == 1.0 {
                            serde_json::Value::Null
                        } else {
                            serde_json::json!(v)
                        },
                    );
                }
            }
            let mut up = t.invert_look;
            if w::switch(
                ui,
                c,
                "Up looks down",
                "Pushing the stick up looks down, as in an aeroplane",
                &mut up,
            ) {
                store.set_setting(
                    "invert_look",
                    if up {
                        true.into()
                    } else {
                        serde_json::Value::Null
                    },
                );
            }
        });
        let _ = time;
    }
}

fn title(s: &Slot) -> &str {
    if s.label.is_empty() {
        &s.slot
    } else {
        &s.label
    }
}
/// Seconds as people say them.
fn long(seconds: f64) -> String {
    let m = (seconds / 60.0) as u64;
    match (m / 60, m % 60) {
        (0, 0) => format!("{} s", seconds as u64),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}
fn ago(time: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let many = |n: u64, what: &str| format!("{n} {what}{} ago", if n == 1 { "" } else { "s" });
    match now.saturating_sub(time) {
        0..60 => "just now".into(),
        s @ 60..3600 => many(s / 60, "minute"),
        s @ 3600..86400 => many(s / 3600, "hour"),
        s => many(s / 86400, "day"),
    }
}

/// A key or button that is taken away when it is pressed.
fn button_chip(ui: &mut Ui, c: &Palette, b: &str, maker: Maker) -> bool {
    let words = button_words(b, maker);
    let g = look::galley(
        ui.painter(),
        &words,
        13.5,
        600.0,
        Color32::WHITE,
        f32::INFINITY,
    );
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 42.0, 30.0), Sense::hover());
    let a = tap(ui, &format!("Take away {words}"), r);
    let p = ui.painter();
    let corner = if is_pad(b) { 15.0 } else { 9.0 };
    p.rect_filled(
        r,
        round(corner),
        look::mix(key_color(c), Color32::WHITE, look::lit(ui, &a) * 0.18),
    );
    p.galley(
        pos2(r.left() + 12.0, r.center().y - g.size().y * 0.5),
        g,
        Color32::WHITE,
    );
    look::icon(
        p,
        icon::CLOSE,
        pos2(r.right() - 16.0, r.center().y),
        11.0,
        2.4,
        Color32::WHITE,
    );
    look::focus(p, &a, r, corner);
    a.on_hover_text("Take it away").clicked()
}

fn keyboard(ui: &Ui, c: &Palette, r: Rect, s: &Sheet) -> Option<&'static str> {
    let u = (r.width() / WIDE).min(r.height() / 6.3);
    let from = pos2(r.center().x - WIDE * u * 0.5, r.center().y - 6.3 * u * 0.5);
    let p = ui.painter().clone();
    let mut pressed = None;
    let mut n = 0;
    for (row, keys) in KEYS.iter().enumerate() {
        let (mut x, y) = (
            from.x,
            from.y + (row as f32 + if row > 0 { 0.3 } else { 0.0 }) * u,
        );
        for (name, width) in keys.iter() {
            let q = Rect::from_min_size(pos2(x, y), vec2(width * u, u)).shrink(u * 0.045);
            x += width * u;
            n += 1;
            if name.is_empty() {
                continue;
            }
            let (m, hit) = s.press(ui, c, name, &format!("key {n}"), q);
            p.rect_filled(q, round(u * 0.2), m.fill);
            let arrow = match *name {
                "up" => Some("M5 15l7-7 7 7"),
                "down" => Some(icon::DOWN),
                "left" => Some(icon::LEFT),
                "right" => Some(icon::RIGHT),
                _ => None,
            };
            match arrow {
                Some(path) => look::icon(&p, path, q.center(), u * 0.36, 2.2, m.ink),
                None => {
                    let words = cap(name, s.maker);
                    let size = if words.chars().count() > 2 { 0.3 } else { 0.38 };
                    look::text(
                        &p,
                        q.center(),
                        Align2::CENTER_CENTER,
                        &words,
                        u * size,
                        550.0,
                        m.ink,
                    );
                }
            }
            pressed = pressed.or(hit.then_some(*name));
        }
    }
    // The mouse.
    let b = Rect::from_min_size(
        pos2(from.x + 19.3 * u, from.y + 0.75 * u),
        vec2(3.2 * u, 5.0 * u),
    );
    p.rect_filled(b, round(1.5 * u), c.fill);
    let top = 2.1 * u;
    let (left, right) = (
        Rect::from_min_size(b.min, vec2(1.6 * u, top)),
        Rect::from_min_size(b.min + vec2(1.6 * u, 0.0), vec2(1.6 * u, top)),
    );
    let corner = (1.5 * u) as u8;
    let small = (0.2 * u) as u8;
    let side = |i: f32| {
        Rect::from_min_size(
            pos2(b.left() - 0.12 * u, b.top() + (2.35 + i * 0.95) * u),
            vec2(0.42 * u, 0.85 * u),
        )
    };
    for (name, q, shape) in [
        (
            "mouse1",
            left,
            egui::CornerRadius {
                nw: corner,
                ne: small,
                sw: small,
                se: small,
            },
        ),
        (
            "mouse2",
            right,
            egui::CornerRadius {
                nw: small,
                ne: corner,
                sw: small,
                se: small,
            },
        ),
        (
            "mouse3",
            Rect::from_center_size(b.min + vec2(1.6 * u, 1.05 * u), vec2(0.56 * u, 1.1 * u)),
            round(0.28 * u),
        ),
        ("mouse5", side(0.0), round(0.18 * u)),
        ("mouse4", side(1.0), round(0.18 * u)),
    ] {
        let (m, hit) = s.press(ui, c, name, name, q);
        // The fill of a free button is that of the mouse itself, so they get an edge.
        p.rect(
            q.shrink(1.0),
            shape,
            if m.fill == c.fill {
                look::mix(c.fill, c.panel, 0.5)
            } else {
                m.fill
            },
            Stroke::new(2.0, c.panel),
            StrokeKind::Inside,
        );
        pressed = pressed.or(hit.then_some(name));
    }
    pressed
}

fn gamepad(ui: &Ui, c: &Palette, r: Rect, s: &Sheet) -> Option<&'static str> {
    let mut pressed = None;
    let side = ((r.width() - 330.0) * 0.5).clamp(120.0, 210.0);
    let p = ui.painter().clone();
    let step = r.height() / SIDES[0].len() as f32;
    let mut over = None;
    for (i, names) in SIDES.iter().enumerate() {
        let x = if i == 0 { r.left() } else { r.right() - side };
        for (n, b) in names.iter().enumerate() {
            let q = Rect::from_min_size(pos2(x, r.top() + n as f32 * step), vec2(side, step - 2.0));
            let (m, hit) = s.press(ui, c, b, &format!("line {b}"), q);
            if ui.rect_contains_pointer(q) {
                over = Some(*b);
            }
            let (chosen, held) = (s.mine(b), s.is_held(b));
            let quiet = !chosen && !held;
            p.rect_filled(
                q,
                round(8.0),
                if quiet {
                    c.fill
                        .gamma_multiply(if over == Some(*b) { 1.0 } else { 0.0 })
                } else {
                    m.fill
                },
            );
            let (ink, soft) = if quiet {
                (c.ink, c.muted)
            } else {
                (m.ink, m.ink)
            };
            let t = look::text(
                &p,
                pos2(q.left() + 8.0, q.center().y),
                Align2::LEFT_CENTER,
                &cap(b, s.maker),
                12.5,
                600.0,
                ink,
            );
            let who = users(s.all, b);
            let words = if who.is_empty() {
                "free".into()
            } else {
                who.join(", ")
            };
            let soft = if who.is_empty() {
                soft.gamma_multiply(0.55)
            } else {
                soft
            };
            look::short(
                &p,
                pos2((t.right() + 8.0).max(q.left() + 92.0), q.center().y),
                &words,
                12.5,
                450.0,
                soft,
                q.right() - (t.right() + 14.0).max(q.left() + 98.0),
            );
            pressed = pressed.or(hit.then_some(*b));
        }
    }
    let middle = Rect::from_min_max(
        pos2(r.left() + side + 8.0, r.top()),
        pos2(r.right() - side - 8.0, r.bottom()),
    );
    let k = (middle.width() / 340.0).min(middle.height() / 260.0);
    let at = |x: f32, y: f32| middle.center() + vec2(x, y + 8.0) * k;
    // The body, in one colour, from round pieces.
    let shell = if c.dark {
        c.dots.gamma_multiply(0.55).to_opaque()
    } else {
        look::mix(c.fill, c.dots, 0.45)
    };
    let shell = look::mix(c.panel, shell, 1.0);
    for side in [-1.0, 1.0] {
        let (a, b) = (at(104.0 * side, -18.0), at(132.0 * side, 74.0));
        p.line_segment([a, b], Stroke::new(66.0 * k, shell));
        p.circle_filled(a, 52.0 * k, shell);
        p.circle_filled(b, 33.0 * k, shell);
    }
    p.rect_filled(
        Rect::from_two_pos(at(-112.0, -70.0), at(112.0, 50.0)),
        round(44.0 * k),
        shell,
    );
    let key = |b: &'static str| {
        let used = !users(s.all, b).is_empty();
        let m = mood(
            c,
            used,
            s.mine(b),
            s.is_held(b),
            if over == Some(b) { 1.0 } else { 0.0 },
        );
        // Black on black would not be seen, and neither would a free one on the body.
        match (used || s.mine(b) || s.is_held(b), c.dark) {
            (true, true) if m.fill == c.dots => Mood { fill: c.tile, ..m },
            (false, _) => Mood {
                fill: look::mix(
                    shell,
                    if c.dark { Color32::WHITE } else { c.panel },
                    if c.dark { 0.14 } else { 0.7 },
                ),
                ..m
            },
            _ => m,
        }
    };
    let ring = |b: &str, q: Rect, corner: f32| {
        if over == Some(b) {
            p.rect_stroke(
                q.expand(3.0),
                round(corner + 3.0),
                Stroke::new(2.0, ORANGE),
                StrokeKind::Outside,
            );
        }
    };
    let press = |b: &'static str, q: Rect| s.press(ui, c, b, &format!("drawn {b}"), q).1;
    for (side, trigger, bumper) in [(-1.0, "pad_lt", "pad_lb"), (1.0, "pad_rt", "pad_rb")] {
        let q = Rect::from_center_size(at(88.0 * side, -114.0), vec2(56.0, 26.0) * k);
        let m = key(trigger);
        p.rect_filled(
            q,
            round(11.0 * k),
            if s.mine(trigger) { m.fill } else { shell },
        );
        let far = s.amount(trigger).clamp(0.0, 1.0);
        if far > 0.0 {
            p.rect_filled(
                Rect::from_min_max(pos2(q.left(), q.bottom() - q.height() * far), q.max),
                round(6.0 * k),
                BLUE,
            );
        }
        ring(trigger, q, 11.0 * k);
        pressed = pressed.or(press(trigger, q).then_some(trigger));
        let q = Rect::from_center_size(at(88.0 * side, -88.0), vec2(74.0, 15.0) * k);
        let m = key(bumper);
        p.rect_filled(
            q,
            round(7.0 * k),
            if users(s.all, bumper).is_empty() && !s.is_held(bumper) {
                shell
            } else if c.dark && !s.mine(bumper) {
                c.dots
            } else {
                m.fill
            },
        );
        ring(bumper, q, 7.0 * k);
        pressed = pressed.or(press(bumper, q).then_some(bumper));
    }
    // Sony has both sticks below, the others have the left one above.
    let (cross, stick) = if s.maker == Maker::PlayStation {
        ((-92.0, -24.0), (-44.0, 30.0))
    } else {
        ((-44.0, 30.0), (-92.0, -24.0))
    };
    for (i, (b, (x, y))) in [("pad_ls", stick), ("pad_rs", (44.0, 30.0))]
        .into_iter()
        .enumerate()
    {
        let (o, q) = (
            at(x, y),
            Rect::from_center_size(at(x, y), Vec2::splat(58.0 * k)),
        );
        p.circle_filled(o, 29.0 * k, c.panel);
        let way: [&'static str; 4] = if i == 0 {
            ["pad_ls_up", "pad_ls_right", "pad_ls_down", "pad_ls_left"]
        } else {
            ["pad_rs_up", "pad_rs_right", "pad_rs_down", "pad_rs_left"]
        };
        for (n, w) in way.into_iter().enumerate() {
            if s.mine(w) || over == Some(w) {
                let turn = n as f32 * 0.25;
                look::arc(
                    &p,
                    o,
                    29.0 * k,
                    turn - 0.1,
                    0.2,
                    Stroke::new(4.0 * k, ORANGE),
                );
            }
        }
        let m = key(b);
        let d = s.held.sticks[i];
        p.circle_filled(o + vec2(d.x, -d.y) * 9.0 * k, 19.0 * k, m.fill);
        ring(b, q, 29.0 * k);
        pressed = pressed.or(press(b, q).then_some(b));
    }
    for (b, x, y) in [
        ("pad_up", 0.0, -1.0),
        ("pad_down", 0.0, 1.0),
        ("pad_left", -1.0, 0.0),
        ("pad_right", 1.0, 0.0),
    ] {
        let q = Rect::from_center_size(
            at(cross.0 + x * 17.0, cross.1 + y * 17.0),
            Vec2::splat(17.0 * k),
        );
        p.rect_filled(q, round(4.0 * k), key(b).fill);
        ring(b, q, 4.0 * k);
        pressed = pressed.or(press(b, q).then_some(b));
    }
    for (b, x, y) in [
        ("pad_y", 0.0, -1.0),
        ("pad_a", 0.0, 1.0),
        ("pad_x", -1.0, 0.0),
        ("pad_b", 1.0, 0.0),
    ] {
        let o = at(92.0 + x * 23.0, -24.0 + y * 23.0);
        let (m, q) = (key(b), Rect::from_center_size(o, Vec2::splat(26.0 * k)));
        p.circle_filled(o, 13.0 * k, m.fill);
        if s.maker == Maker::PlayStation {
            let path = match b {
                "pad_y" => "M12 4l9 15H3z",
                "pad_a" => "M5 5l14 14M19 5L5 19",
                "pad_x" => "M5 5h14v14H5z",
                _ => "M12 3.500a8.500 8.500 0 1 0 .01 0",
            };
            look::icon(&p, path, o, 13.0 * k, 2.4, m.ink);
        } else {
            look::text(
                &p,
                o,
                Align2::CENTER_CENTER,
                &cap(b, s.maker),
                13.0 * k,
                650.0,
                m.ink,
            );
        }
        ring(b, q, 13.0 * k);
        pressed = pressed.or(press(b, q).then_some(b));
    }
    for (b, x) in [("pad_back", -24.0), ("pad_start", 24.0)] {
        let q = Rect::from_center_size(at(x, -32.0), vec2(20.0, 11.0) * k);
        p.rect_filled(q, round(5.5 * k), key(b).fill);
        ring(b, q, 5.5 * k);
        pressed = pressed.or(press(b, q).then_some(b));
    }
    let name = s.held.name.as_deref().unwrap_or("No gamepad is connected");
    look::short(
        &p,
        pos2(
            middle.center().x
                - look::galley(&p, name, 12.5, 450.0, c.muted, f32::INFINITY)
                    .size()
                    .x
                    .min(middle.width())
                    * 0.5,
            middle.bottom() - 8.0,
        ),
        name,
        12.5,
        450.0,
        c.muted,
        middle.width(),
    );
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::tests::Folder;

    #[test]
    fn every_button_is_drawn_once() {
        for (name, _) in KEYS
            .iter()
            .flat_map(|r| r.iter())
            .filter(|k| !k.0.is_empty())
        {
            assert!(is_button(name), "{name}");
        }
        let all: HashSet<&str> = SIDES.iter().flatten().copied().collect();
        assert_eq!(all.len(), 24);
        assert!(all.iter().all(|b| is_button(b) && is_pad(b)));
    }

    #[test]
    fn buttons_are_given_taken_away_and_brought_back() {
        let folder = Folder::new("controls-page");
        let doc = Doc::open(&folder.0.join("project"), None).unwrap();
        let store = folder.store();
        let mut page = Page::default();
        page.settle(&store, &doc).unwrap();
        // What was changed while playing doesn't hide what the page shows.
        store.bind("jump", "j").unwrap();
        page.wait = Some(Wait {
            action: "jump".into(),
            pad: false,
            got: None,
            since: 0.0,
        });
        assert!(
            page.heard(&store, "pad_a", true) && page.wait.as_ref().unwrap().got.is_none(),
            "a gamepad isn't what it waits for"
        );
        assert!(page.heard(&store, "k", true));
        assert_eq!(store.controls().find("jump").unwrap().keys, ["space", "k"]);
        page.wait = None;
        assert!(
            !page.heard(&store, "k", true),
            "now it is a key like any other"
        );
        page.settle(&store, &doc).unwrap();
        assert_eq!(Controls::load(&doc.root).unwrap(), store.usual());
        toggle(&store, "jump", "space").unwrap();
        page.step(&store, &doc, true).unwrap();
        assert_eq!(store.usual().find("jump").unwrap().keys, ["space", "k"]);
        page.step(&store, &doc, true).unwrap();
        assert_eq!(store.usual(), Controls::default());
        page.step(&store, &doc, false).unwrap();
        assert_eq!(
            Controls::load(&doc.root)
                .unwrap()
                .find("jump")
                .unwrap()
                .keys,
            ["space", "k"]
        );
        // Esc leaves everything as it was.
        page.wait = Some(Wait {
            action: "jump".into(),
            pad: false,
            got: None,
            since: 0.0,
        });
        assert!(page.heard(&store, "escape", true) && page.wait.is_none());
        assert_eq!(
            (
                plain("Open the map!"),
                free(&store.usual(), "jump"),
                free(&store.usual(), "up")
            ),
            ("open_the_map".into(), "jump_2".into(), "up_2".into())
        );
    }
}

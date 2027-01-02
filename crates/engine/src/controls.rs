//! What a player can do, by name, and the keys and gamepad buttons for it.
//!
//! A game asks for "jump" and not for the space bar, so players can change their keys and use a gamepad.
//! The game's own list is `controls.json` in the project. What a player has changed is kept with their saves.

use crate::save::Store;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

/// Something a player can do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Action {
    /// What scripts call it.
    pub name: String,
    /// What players read.
    pub label: String,
    /// Keys and mouse buttons. Each of them does it.
    pub keys: Vec<String>,
    /// Buttons, triggers and stick directions of a gamepad.
    pub pad: Vec<String>,
}

impl Action {
    pub fn buttons(&self, pad: bool) -> &Vec<String> {
        if pad { &self.pad } else { &self.keys }
    }
    fn buttons_mut(&mut self, pad: bool) -> &mut Vec<String> {
        if pad { &mut self.pad } else { &mut self.keys }
    }
}

/// `controls.json` in the project folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Controls {
    pub actions: Vec<Action>,
    /// Degrees a second that a stick turns the view when it is pushed all the way.
    pub stick_turn: f32,
    /// How far a stick moves before it counts, from 0 to 0.9. Old sticks don't rest quite in the middle.
    pub dead_zone: f32,
}

/// Name, label, keys, gamepad. The engine itself uses the first ten.
const USUAL: [(&str, &str, &[&str], &[&str]); 13] = [
    ("move_forward", "Walk forward", &["w"], &["pad_ls_up"]),
    ("move_back", "Walk back", &["s"], &["pad_ls_down"]),
    ("move_left", "Walk left", &["a"], &["pad_ls_left"]),
    ("move_right", "Walk right", &["d"], &["pad_ls_right"]),
    ("jump", "Jump", &["space"], &["pad_a"]),
    ("run", "Run", &["shift"], &["pad_ls", "pad_lb"]),
    ("look_up", "Look up", &[], &["pad_rs_up"]),
    ("look_down", "Look down", &[], &["pad_rs_down"]),
    ("look_left", "Look left", &[], &["pad_rs_left"]),
    ("look_right", "Look right", &[], &["pad_rs_right"]),
    ("use", "Use", &["e"], &["pad_x"]),
    ("primary", "Main action", &["mouse1"], &["pad_rt"]),
    ("secondary", "Second action", &["mouse2"], &["pad_lt"]),
];
/// Only in games whose player has fast movement. The first key and button that the game doesn't use otherwise is taken.
const AGILE: [(&str, &str, &[&str], &[&str]); 2] = [
    ("dash", "Dash", &["q", "mouse4", "v"], &["pad_rb", "pad_y", "pad_rs"]),
    ("crouch", "Crouch and slide", &["ctrl", "c", "z"], &["pad_b", "pad_rs", "pad_down"]),
];
/// Only in games with a player who has the script `champion`.
const CHAMPION: [(&str, &str, &[&str], &[&str]); 5] = [
    ("ability_1", "First ability", &["1", "f1"], &["pad_y", "pad_up"]),
    ("ability_2", "Second ability", &["2", "f2"], &["pad_left", "pad_y"]),
    ("ability_3", "Third ability", &["3", "f3"], &["pad_right", "pad_y"]),
    ("ability_4", "Great ability", &["4", "f4"], &["pad_up", "pad_down"]),
    ("market", "Market", &["b", "tab"], &["pad_down", "pad_back"]),
];
/// Only where a champion is played from above, with the mouse.
const ABOVE: [(&str, &str, &[&str], &[&str]); 7] = [
    ("order", "Walk, or attack what is there", &["mouse2"], &["pad_a"]),
    ("attack_move", "Attack on the way", &["a"], &["pad_x"]),
    ("stop", "Stand still", &["s"], &["pad_b"]),
    ("recall", "Go home", &["b"], &["pad_ls"]),
    ("learn", "Learn, held with an ability", &["ctrl"], &["pad_lb"]),
    ("center", "Look at your champion", &["space"], &["pad_rs"]),
    ("follow", "Camera follows or stays", &["y"], &["pad_guide"]),
];
/// What other keys do there than elsewhere: the usual ones, and those for games seen from above, where walking is done with the mouse.
type Swap = (&'static str, &'static [&'static str], &'static [&'static str]);
const SWAPS: [Swap; 15] = [
    ("move_forward", &["w"], &["up"]), ("move_back", &["s"], &["down"]), ("move_left", &["a"], &["left"]), ("move_right", &["d"], &["right"]),
    ("jump", &["space"], &[]), ("run", &["shift"], &[]), ("use", &["e"], &[]), ("secondary", &["mouse2"], &[]), ("dash", &["q"], &[]), ("crouch", &["ctrl"], &[]),
    ("ability_1", &["1"], &["q"]), ("ability_2", &["2"], &["w"]), ("ability_3", &["3"], &["e"]), ("ability_4", &["4"], &["r"]), ("market", &["b"], &["p"]),
];
/// How many of them are needed by the engine, so that they can't be taken away.
pub const BUILT_IN: usize = 10;
const MOST_ACTIONS: usize = 200;
const MOST_BUTTONS: usize = 6;

/// Every button of a gamepad: its name, and what is written on it for Xbox, PlayStation and Nintendo.
pub const PAD: [(&str, [&str; 3]); 26] = [
    ("pad_a", ["A", "Cross", "B"]),
    ("pad_b", ["B", "Circle", "A"]),
    ("pad_x", ["X", "Square", "Y"]),
    ("pad_y", ["Y", "Triangle", "X"]),
    ("pad_lb", ["LB", "L1", "L"]),
    ("pad_rb", ["RB", "R1", "R"]),
    ("pad_lt", ["LT", "L2", "ZL"]),
    ("pad_rt", ["RT", "R2", "ZR"]),
    ("pad_back", ["View", "Create", "Minus"]),
    ("pad_start", ["Menu", "Options", "Plus"]),
    ("pad_guide", ["Xbox", "PS", "Home"]),
    ("pad_ls", ["Press left stick", "L3", "Press left stick"]),
    ("pad_rs", ["Press right stick", "R3", "Press right stick"]),
    ("pad_up", ["D-pad up"; 3]),
    ("pad_down", ["D-pad down"; 3]),
    ("pad_left", ["D-pad left"; 3]),
    ("pad_right", ["D-pad right"; 3]),
    ("pad_ls_up", ["Left stick up"; 3]),
    ("pad_ls_down", ["Left stick down"; 3]),
    ("pad_ls_left", ["Left stick left"; 3]),
    ("pad_ls_right", ["Left stick right"; 3]),
    ("pad_rs_up", ["Right stick up"; 3]),
    ("pad_rs_down", ["Right stick down"; 3]),
    ("pad_rs_left", ["Right stick left"; 3]),
    ("pad_rs_right", ["Right stick right"; 3]),
    ("pad_touch", ["Share", "Touchpad", "Capture"]),
];
const STICKS: [[&str; 4]; 2] = [
    ["pad_ls_right", "pad_ls_left", "pad_ls_up", "pad_ls_down"],
    ["pad_rs_right", "pad_rs_left", "pad_rs_up", "pad_rs_down"],
];
const TRIGGERS: [&str; 2] = ["pad_lt", "pad_rt"];
/// Keys with names of more than one letter, and the words for them.
const KEYS: [(&str, &str); 72] = [
    ("space", "Space"), ("shift", "Shift"), ("ctrl", "Ctrl"), ("alt", "Alt"), ("tab", "Tab"), ("enter", "Enter"), ("escape", "Esc"),
    ("up", "Up arrow"), ("down", "Down arrow"), ("left", "Left arrow"), ("right", "Right arrow"), ("backspace", "Backspace"),
    ("delete", "Delete"), ("insert", "Insert"), ("home", "Home"), ("end", "End"), ("pageup", "Page up"), ("pagedown", "Page down"),
    ("capslock", "Caps Lock"), ("minus", "-"), ("equal", "="), ("bracketleft", "["), ("bracketright", "]"), ("backslash", "\\"),
    ("semicolon", ";"), ("quote", "'"), ("backquote", "`"), ("comma", ","), ("period", "."), ("slash", "/"), ("intlbackslash", "<"),
    ("mouse1", "Left mouse button"), ("mouse2", "Right mouse button"), ("mouse3", "Middle mouse button"),
    ("mouse4", "Back mouse button"), ("mouse5", "Forward mouse button"), ("wheel_up", "Wheel up"), ("wheel_down", "Wheel down"),
    ("numpad0", "Num 0"), ("numpad1", "Num 1"), ("numpad2", "Num 2"), ("numpad3", "Num 3"), ("numpad4", "Num 4"), ("numpad5", "Num 5"),
    ("numpad6", "Num 6"), ("numpad7", "Num 7"), ("numpad8", "Num 8"), ("numpad9", "Num 9"), ("numpadadd", "Num +"),
    ("numpadsubtract", "Num -"), ("numpadmultiply", "Num *"), ("numpaddivide", "Num /"), ("numpaddecimal", "Num ."), ("numpadenter", "Num Enter"),
    ("numlock", "Num Lock"), ("scrolllock", "Scroll Lock"), ("pause", "Pause"), ("printscreen", "Print Screen"), ("contextmenu", "Menu"),
    ("f1", "F1"), ("f2", "F2"), ("f3", "F3"), ("f4", "F4"), ("f5", "F5"), ("f6", "F6"), ("f7", "F7"), ("f8", "F8"), ("f9", "F9"), ("f10", "F10"),
    ("f11", "F11"), ("f12", "F12"), ("fn", "Fn"),
];

/// Who made a gamepad, for the words on its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Maker {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

pub fn is_pad(button: &str) -> bool {
    button.starts_with("pad_")
}

/// Whether a key, mouse button or gamepad button has this name.
pub fn is_button(name: &str) -> bool {
    let one = name.len() == 1 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    one || KEYS.iter().any(|k| k.0 == name) || PAD.iter().any(|p| p.0 == name)
}

/// What is written on a key or button.
pub fn button_words(name: &str, maker: Maker) -> String {
    if let Some(p) = PAD.iter().find(|p| p.0 == name) {
        return p.1[maker as usize].into();
    }
    KEYS.iter().find(|k| k.0 == name).map_or_else(|| name.to_uppercase(), |k| k.1.into())
}

impl Default for Controls {
    fn default() -> Self {
        let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        let actions = USUAL.iter().map(|(name, label, keys, pad)| Action { name: (*name).into(), label: (*label).into(), keys: all(keys), pad: all(pad) });
        Self { actions: actions.collect(), stick_turn: 190.0, dead_zone: 0.16 }
    }
}

impl Controls {
    pub fn load(root: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(root.join("controls.json")) {
            Ok(text) => serde_json::from_str::<Self>(&text).map_err(|e| e.to_string()).and_then(Self::checked).map_err(|e| format!("controls.json: {e}")),
            Err(_) => Ok(Self::default()),
        }
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(root.join("controls.json"), text).map_err(|e| format!("controls.json: {e}"))
    }

    /// The same list with what fast movement needs, as far as the game has no such actions of its own.
    pub fn with_agile(self) -> Self {
        self.with(&AGILE)
    }
    /// The same list with the abilities of a champion.
    pub fn with_champion(self) -> Self {
        self.with(&CHAMPION)
    }
    /// The same list for a champion that is played from above, or back again. Keys that the game has chosen itself stay.
    pub fn from_above(mut self, on: bool) -> Self {
        for (name, usual, above) in SWAPS {
            let (from, to) = if on { (usual, above) } else { (above, usual) };
            if let Some(a) = self.find_mut(name).filter(|a| a.keys == from) {
                a.keys = to.iter().map(|k| k.to_string()).collect();
            }
        }
        if on {
            return self.with(&ABOVE);
        }
        self.actions.retain(|a| !ABOVE.iter().any(|(name, _, keys, _)| a.name == *name && a.keys == *keys));
        self
    }
    fn with(mut self, more: &[(&str, &str, &[&str], &[&str])]) -> Self {
        for &(name, label, keys, pad) in more {
            if self.find(name).is_none() {
                let free = |l: &[&str], pad: bool| l.iter().find(|b| !self.actions.iter().any(|a| a.buttons(pad).iter().any(|o| o == *b))).map(|b| b.to_string()).into_iter().collect();
                let (keys, pad) = (free(keys, false), free(pad, true));
                self.actions.push(Action { name: name.into(), label: label.into(), keys, pad });
            }
        }
        self
    }

    /// Puts back what the engine itself needs, and finds mistakes.
    pub fn checked(mut self) -> Result<Self, String> {
        for (i, a) in Self::default().actions.into_iter().take(BUILT_IN).enumerate() {
            match self.actions.iter().position(|b| b.name == a.name) {
                // Always in the same order, so that lists look alike.
                Some(at) => {
                    let own = self.actions.remove(at);
                    self.actions.insert(i.min(self.actions.len()), own);
                }
                None => self.actions.insert(i.min(self.actions.len()), a),
            }
        }
        if self.actions.len() > MOST_ACTIONS {
            return Err(format!("there can be at most {MOST_ACTIONS} actions"));
        }
        let mut seen = HashSet::new();
        for a in &mut self.actions {
            let plain = !a.name.is_empty() && a.name.len() <= 40 && a.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !plain {
                return Err(format!("'{}' can't be the name of an action. Use small letters, digits and _", a.name));
            }
            if is_button(&a.name) || is_pad(&a.name) {
                return Err(format!("'{}' is the name of a key or button, so an action needs another one", a.name));
            }
            if !seen.insert(a.name.clone()) {
                return Err(format!("there are two actions with the name '{}'", a.name));
            }
            if a.label.trim().is_empty() {
                a.label = in_words(&a.name);
            }
            a.label = a.label.chars().take(60).collect();
            for pad in [false, true] {
                let list = a.buttons_mut(pad);
                let mut seen = HashSet::new();
                list.retain(|b| seen.insert(b.clone()));
                if list.len() > MOST_BUTTONS {
                    return Err(format!("'{}' has more than {MOST_BUTTONS} buttons", a.name));
                }
                if let Some(b) = list.iter().find(|b| !is_button(b) || is_pad(b) != pad) {
                    let b = b.clone();
                    return Err(format!("'{b}' is not a {} for '{}'", if pad { "gamepad button" } else { "key or mouse button" }, a.name));
                }
            }
        }
        if !self.stick_turn.is_finite() || !self.dead_zone.is_finite() {
            return Err("stick_turn and dead_zone must be numbers".into());
        }
        self.stick_turn = self.stick_turn.clamp(20.0, 720.0);
        self.dead_zone = self.dead_zone.clamp(0.0, 0.9);
        Ok(self)
    }

    /// Changes from AI tools: actions by name with the fields to set, names to remove, and the other settings.
    pub fn changed(&self, v: &serde_json::Value) -> Result<Self, String> {
        let mut new = self.clone();
        for a in v["actions"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().ok_or("every action needs a name")?;
            let mut all = serde_json::to_value(new.find(name).cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
            for (k, v) in a.as_object().into_iter().flatten() {
                all[k] = v.clone();
            }
            let done: Action = serde_json::from_value(all).map_err(|e| format!("action '{name}': {e}"))?;
            match new.find_mut(name) {
                Some(old) => *old = done,
                None => new.actions.push(done),
            }
        }
        for name in v["remove"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
            if USUAL[..BUILT_IN].iter().any(|u| u.0 == name) {
                return Err(format!("the engine needs '{name}' itself. Give it no keys and no pad buttons to switch it off"));
            }
            new.actions.retain(|a| a.name != name);
        }
        let number = |k: &str, old: f32| v[k].as_f64().map_or(old, |n| n as f32);
        (new.stick_turn, new.dead_zone) = (number("stick_turn", new.stick_turn), number("dead_zone", new.dead_zone));
        new.checked()
    }

    pub fn find(&self, name: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == name)
    }
    pub fn find_mut(&mut self, name: &str) -> Option<&mut Action> {
        self.actions.iter_mut().find(|a| a.name == name)
    }

    /// Give an action this button in place of the others of its kind. An action that had it before loses it,
    /// unless both belonged together from the start.
    pub fn bind(&mut self, action: &str, button: &str) -> Result<(), String> {
        if !is_button(button) {
            return Err(format!("there is no key or button '{button}'"));
        }
        let pad = is_pad(button);
        let old = self.find(action).ok_or_else(|| format!("there is no action '{action}'"))?.buttons(pad).clone();
        if old.iter().any(|b| b == button) {
            self.find_mut(action).into_iter().for_each(|a| *a.buttons_mut(pad) = vec![button.into()]);
            return Ok(());
        }
        for a in &mut self.actions {
            let mine = a.name == action;
            let list = a.buttons_mut(pad);
            if mine {
                *list = vec![button.into()];
            } else if let Some(i) = list.iter().position(|b| b == button) {
                // They change places, so that nothing is left without a button.
                match old.first().filter(|o| list.len() == 1 && !list.contains(o)) {
                    Some(o) => list[i] = o.clone(),
                    None => drop(list.remove(i)),
                }
            }
        }
        Ok(())
    }

    /// The first key or button of an action, in words. Empty when it has none.
    pub fn words(&self, action: &str, pad: bool, maker: Maker) -> String {
        self.find(action).and_then(|a| a.buttons(pad).first()).map_or(String::new(), |b| button_words(b, maker))
    }
}

/// "open_map" to "Open map".
pub fn in_words(name: &str) -> String {
    let text = name.replace('_', " ");
    let mut c = text.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What the player's movement needs from the keys and sticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    /// x: right, y: forward. A stick goes as far as it is pushed.
    pub walk: Vec2,
    pub run: bool,
    /// The jump button is held.
    pub jump: bool,
    pub crouch: bool,
    /// How fast to turn to the right and up, from -1 to 1.
    pub look: Vec2,
}

/// Keys, mouse buttons and the gamepad, by plain names such as "w", "space", "mouse1" and "pad_a".
#[derive(Clone, Debug, Default)]
pub struct Buttons {
    down: HashSet<String>,
    /// Pressed since the last step.
    pressed: HashSet<String>,
    /// The line from the camera through the mouse pointer.
    pub pointer: (Vec3, Vec3),
    /// Where the mouse is in the window, from 0 to 1, and how wide the window is for its height.
    pub mouse: Vec2,
    pub aspect: f32,
    /// A script wants the mouse to stay in the window, for views that move at the edges.
    pub keep_mouse: bool,
    /// The gamepad was used last, and not the keyboard or mouse.
    pub with_pad: bool,
    pub maker: Maker,
    /// The jump button was pressed since this was last asked.
    jump: bool,
    /// The same for the dash button.
    dash: bool,
    /// Left and right, without what the dead zone takes away.
    sticks: [Vec2; 2],
    triggers: [f32; 2],
    /// Clicking the stick makes the player run until the stick is let go, because nobody can hold it down.
    runs_on: bool,
    /// The action that waits for its new button, and whether that is one of the gamepad.
    catch: Option<(String, bool)>,
    /// What was pressed for it, and the action.
    pub caught: Option<(String, String)>,
    store: Rc<Store>,
    /// The last answer of `moves`, until something changes.
    moves: Cell<Option<(u64, Moves)>>,
}

impl Buttons {
    pub fn new(store: Rc<Store>) -> Self {
        Self { store, ..Default::default() }
    }

    /// A key or button goes down or up.
    pub fn press(&mut self, name: &str, down: bool) {
        self.moves.set(None);
        if !down {
            self.down.remove(name);
            return;
        }
        let pad = is_pad(name);
        if let Some((action, wants_pad)) = self.catch.take() {
            if matches!(name, "escape" | "pad_start") {
                self.down.insert(name.into());
                return;
            }
            if pad != wants_pad || !is_button(name) {
                self.catch = Some((action, wants_pad));
                return;
            }
            // It is held now, but doesn't do anything yet.
            self.down.insert(name.into());
            if self.store.bind(&action, name).is_ok() {
                self.caught = Some((action, name.into()));
            }
            return;
        }
        self.with_pad = pad;
        if self.down.insert(name.into()) {
            self.pressed.insert(name.into());
            let controls = self.store.controls();
            let of = |action: &str| controls.find(action).is_some_and(|a| a.buttons(pad).iter().any(|b| b == name)) || name == action;
            self.jump |= of("jump");
            self.dash |= of("dash");
            if name == "pad_ls" && of("run") {
                self.runs_on = true;
            }
        }
    }

    /// The left (0) or right (1) stick. Right and up are positive.
    pub fn stick(&mut self, which: usize, to: Vec2) {
        let dead = self.store.controls().dead_zone;
        let far = to.length().min(1.0);
        // It begins softly at the edge of the dead zone, in any direction.
        let to = if far <= dead { Vec2::ZERO } else { to.normalize_or_zero() * ((far - dead) / (1.0 - dead)) };
        if self.sticks[which] == to {
            return;
        }
        self.sticks[which] = to;
        self.moves.set(None);
        // Half a push is enough to tell that the gamepad is in use.
        self.with_pad |= to != Vec2::ZERO && self.catch.is_none();
        if which == 0 && to.length() < 0.25 {
            self.runs_on = false;
        }
        for (name, far) in STICKS[which].into_iter().zip([to.x, -to.x, to.y, -to.y]) {
            self.push(name, far);
        }
    }
    /// The left (0) or right (1) trigger, from 0 to 1.
    pub fn trigger(&mut self, which: usize, to: f32) {
        if self.triggers[which] == to {
            return;
        }
        self.triggers[which] = to;
        self.moves.set(None);
        self.push(TRIGGERS[which], to);
    }
    /// It counts as pressed from the middle on, and as let go a little before that.
    fn push(&mut self, name: &'static str, far: f32) {
        let was = self.down.contains(name);
        if far > 0.5 && !was {
            self.press(name, true);
        } else if far < 0.35 && was {
            self.press(name, false);
        }
    }

    /// Nothing is held any more, as when the window is left.
    pub fn let_go(&mut self) {
        self.down.clear();
        (self.sticks, self.triggers, self.runs_on, self.jump, self.dash) = (Default::default(), Default::default(), false, false, false);
        self.moves.set(None);
    }
    /// Everything that is held, and what was pressed since the last step, by the names of keys and buttons.
    pub fn held(&self) -> impl Iterator<Item = &String> {
        self.down.iter()
    }
    pub fn fresh(&self) -> impl Iterator<Item = &String> {
        self.pressed.iter()
    }
    pub fn end_step(&mut self) {
        self.pressed.clear();
    }

    fn any(&self, name: &str, of: &HashSet<String>) -> bool {
        // Most steps have nothing pressed, and then there is nothing to look up.
        !of.is_empty() && (of.contains(name) || self.store.controls().find(name).is_some_and(|a| a.keys.iter().chain(&a.pad).any(|b| of.contains(b))))
    }
    /// Whether exactly this key or button is held.
    pub fn holds(&self, button: &str) -> bool {
        self.down.contains(button)
    }
    /// Whether a key, a button, or any button of an action is held.
    pub fn is_down(&self, name: &str) -> bool {
        self.any(name, &self.down)
    }
    pub fn was_pressed(&self, name: &str) -> bool {
        self.any(name, &self.pressed)
    }
    /// How far a button or action is pushed, from 0 to 1. Only triggers and sticks have something in between.
    pub fn amount(&self, name: &str) -> f32 {
        let one = |b: &str| {
            let stick = |s: usize| STICKS[s].iter().position(|n| *n == b).map(|i| [self.sticks[s].x, -self.sticks[s].x, self.sticks[s].y, -self.sticks[s].y][i].max(0.0));
            let trigger = || TRIGGERS.iter().position(|n| *n == b).map(|i| self.triggers[i]);
            // AI tools press them without a gamepad.
            let held = self.down.contains(b) as u32 as f32;
            stick(0).or_else(|| stick(1)).or_else(trigger).filter(|v| *v > 0.0).unwrap_or(held)
        };
        let own = one(name);
        self.store.controls().find(name).map_or(own, |a| a.keys.iter().chain(&a.pad).map(|b| one(b)).fold(own, f32::max))
    }

    pub fn moves(&self) -> Moves {
        let now = self.store.revision();
        if let Some((seen, m)) = self.moves.get()
            && seen == now
        {
            return m;
        }
        let between = |a: &str, b: &str| self.amount(a) - self.amount(b);
        let m = Moves {
            walk: Vec2::new(between("move_right", "move_left"), between("move_forward", "move_back")).clamp_length_max(1.0),
            run: self.runs_on || self.is_down("run"),
            jump: self.is_down("jump"),
            crouch: self.is_down("crouch"),
            look: Vec2::new(between("look_right", "look_left"), between("look_up", "look_down")).clamp_length_max(1.0),
        };
        self.moves.set(Some((now, m)));
        m
    }
    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jump)
    }
    pub fn take_dash(&mut self) -> bool {
        std::mem::take(&mut self.dash)
    }
    /// Where the right stick points.
    pub fn aim(&self) -> Option<Vec2> {
        Some(self.sticks[1]).filter(|s| self.with_pad && *s != Vec2::ZERO)
    }

    /// The next key, or the next button of the gamepad, becomes the one for this action. Escape or Menu leaves it as it was.
    pub fn catch(&mut self, action: &str, pad: bool) -> Result<(), String> {
        if self.store.controls().find(action).is_none() {
            return Err(format!("there is no action '{action}'"));
        }
        self.catch = Some((action.into(), pad));
        Ok(())
    }
    /// The action that waits for its new button.
    pub fn catching(&self) -> Option<&str> {
        self.catch.as_ref().map(|c| c.0.as_str())
    }
    pub fn stop_catching(&mut self) {
        self.catch = None;
    }
    /// The key or button for an action, in words that fit what the player uses now.
    pub fn words(&self, action: &str) -> String {
        let controls = self.store.controls();
        let first = controls.words(action, self.with_pad, self.maker);
        if first.is_empty() { controls.words(action, !self.with_pad, self.maker) } else { first }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_completed_and_checked() {
        let own = |v: serde_json::Value| serde_json::from_value::<Controls>(v).unwrap().checked();
        let c = own(serde_json::json!({ "actions": [{ "name": "open_map", "keys": ["m", "m"] }, { "name": "jump", "keys": ["up"] }] })).unwrap();
        assert_eq!((c.actions.len(), c.actions[BUILT_IN].label.as_str(), c.actions[BUILT_IN].keys.len()), (BUILT_IN + 1, "Open map", 1));
        assert_eq!((c.actions[4].name.as_str(), &c.actions[4].keys[..]), ("jump", &["up".to_string()][..]));
        for bad in [
            serde_json::json!({ "name": "left" }),
            serde_json::json!({ "name": "pad_thing" }),
            serde_json::json!({ "name": "Open map" }),
            serde_json::json!({ "name": "map", "keys": ["pad_a"] }),
            serde_json::json!({ "name": "map", "pad": ["pad_q"] }),
        ] {
            assert!(own(serde_json::json!({ "actions": [bad] })).is_err(), "{bad}");
        }
        assert_eq!(Controls::default().checked().unwrap(), Controls::default());
        let c = Controls::default().changed(&serde_json::json!({ "actions": [{ "name": "dodge", "keys": ["c"], "pad": ["pad_b"] }, { "name": "jump", "keys": [] }], "remove": ["use"], "dead_zone": 0.3 })).unwrap();
        assert_eq!((c.find("dodge").unwrap().label.as_str(), c.find("jump").unwrap().pad.len(), c.find("use"), c.dead_zone), ("Dodge", 1, None, 0.3));
        assert!(c.changed(&serde_json::json!({ "remove": ["jump"] })).is_err());
    }

    #[test]
    fn a_new_button_changes_places_with_the_old_one() {
        let mut c = Controls::default();
        c.bind("jump", "e").unwrap();
        assert_eq!((c.find("jump").unwrap().keys.clone(), c.find("use").unwrap().keys.clone()), (vec!["e".to_string()], vec!["space".to_string()]));
        c.bind("jump", "pad_lb").unwrap();
        // Running still has its other button.
        assert_eq!(c.find("run").unwrap().pad, ["pad_ls"]);
        assert!(c.bind("fly", "e").is_err() && c.bind("jump", "nothing").is_err());
    }

    #[test]
    fn sticks_walk_as_far_as_they_are_pushed() {
        let mut b = Buttons::default();
        b.stick(0, Vec2::new(0.0, 0.1));
        assert_eq!(b.moves(), Moves::default(), "a stick that rests");
        b.stick(0, Vec2::new(0.0, 0.58));
        let half = b.moves().walk;
        assert!((half.y - 0.5).abs() < 0.01 && half.x == 0.0 && b.with_pad, "{half}");
        b.press("pad_ls", true);
        b.press("pad_ls", false);
        b.stick(0, Vec2::new(0.0, 1.0));
        assert!(b.moves().run && b.moves().walk.y == 1.0 && b.is_down("move_forward"));
        b.stick(0, Vec2::ZERO);
        assert!(!b.moves().run && !b.is_down("move_forward"));
        b.press("w", true);
        b.press("d", true);
        assert!((b.moves().walk.length() - 1.0).abs() < 1e-4 && !b.with_pad);
        b.trigger(1, 0.7);
        assert!(b.is_down("primary") && b.amount("primary") == 0.7);
        b.let_go();
        assert_eq!(b.moves(), Moves::default());
    }

    #[test]
    fn the_next_press_becomes_the_button() {
        let store = Rc::new(Store::default());
        let mut b = Buttons::new(store.clone());
        b.catch("jump", true).unwrap();
        b.press("k", true);
        assert_eq!(b.catching(), Some("jump"), "a key is not what it waits for");
        b.stick(1, Vec2::new(0.0, 1.0));
        assert_eq!(store.controls().find("jump").unwrap().pad, ["pad_rs_up"]);
        assert!(b.caught.take().is_some() && b.catching().is_none() && !b.was_pressed("jump"));
        b.catch("jump", false).unwrap();
        b.press("escape", true);
        assert!(b.catching().is_none() && store.controls().find("jump").unwrap().keys == ["space"]);
        b.press("space", true);
        assert!(b.holds("escape") && b.take_jump() && !b.take_jump() && b.was_pressed("jump") && b.words("jump") == "Space");
    }
}

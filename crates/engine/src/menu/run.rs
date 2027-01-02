//! Screens in a running game: which are open, what the player does with them, and the values they show.
//!
//! It knows nothing about windows or files of settings. What others have to do waits in `asks`, `messages` and `sounds`.
//! It goes by real time, because menus also move while the game stands still.

use super::layout::{self, Ask as Places, Placed};
use super::paint::{self, Canvas, Now};
use super::theme::Skin;
use super::values::{self, Known, Values, number, plain, truth};
use super::{Do, Element, Kind, Nav, Screen, badge};
use egui::{Painter, Pos2, Rect, Vec2, vec2};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What a menu wants from the program around the game.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Quit,
    Restart,
    Scene(String),
    Setting(String, Value),
    /// Wait for a new key for this action.
    Bind(String),
    ResetSettings,
    ResetKeys,
    Save(String),
    Load(String),
}

/// What the mouse and keyboard have done since the last picture.
#[derive(Clone, Debug, Default)]
pub struct Hand {
    /// Where the mouse is, in points, if it is free.
    pub at: Option<Pos2>,
    pub moved: bool,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    /// Above 0 is up.
    pub wheel: f32,
    /// For a text field: what was typed, how many letters go, and whether it is done.
    pub text: String,
    pub erase: usize,
    pub done: bool,
}

struct Open {
    name: String,
    s: Screen,
    /// When it was first drawn. Nothing yet for a new one.
    since: Option<f64>,
    closing: Option<f64>,
    focus: Option<String>,
    scroll: HashMap<String, f32>,
    /// What is lit, and how much.
    lit: HashMap<String, f32>,
    /// What bars show, what follows behind, and how long that has waited.
    parts: HashMap<String, (f32, f32, f32)>,
    /// What badges show and when they began to play.
    badges: HashMap<String, Playing>,
    /// Where everything was in the last picture.
    placed: Vec<Placed>,
}

/// A badge that is on a screen.
struct Playing {
    name: String,
    value: Option<Value>,
    plays: bool,
    /// Nothing until its pictures are there.
    began: Option<f64>,
    /// How far its sounds have come.
    heard: f32,
}

impl Open {
    fn live(&self) -> bool {
        self.closing.is_none()
    }
}

#[derive(Default)]
pub struct Menus {
    /// The folder of the project.
    root: PathBuf,
    /// The theme of screens that don't choose one.
    pub theme: String,
    /// The screen that Escape opens, or nothing.
    pub pause: String,
    /// Displays first, then menus. The last one is in front.
    open: Vec<Open>,
    /// Screens that scripts have changed, or that were used before.
    known: HashMap<String, Screen>,
    pub values: Values,
    /// Copies of the player's settings and of the words for keys.
    pub settings: Values,
    pub keys: BTreeMap<String, String>,
    /// The action that waits for a new key.
    pub catching: Option<String>,
    /// For scripts: the name of a message and what comes with it.
    pub messages: Vec<(String, Value)>,
    /// What went wrong, for the log.
    pub errors: Vec<String>,
    pub wishes: Vec<Wish>,
    pub sounds: Vec<String>,
    /// The next picture is different.
    pub dirty: bool,
    /// Something moves by itself.
    moving: bool,
    /// When something begins to move again.
    wake: Option<Instant>,
    /// Keys or a gamepad were used last, not the mouse.
    by_keys: bool,
    /// What the mouse holds down.
    held: Option<String>,
    /// The text field that is being written in.
    writing: Option<String>,
    last: Option<f64>,
    /// Nobody watches it come in, as in pictures for AI tools.
    pub at_once: bool,
    /// A cutscene fills the screen, and displays are out of the way.
    pub filmed: bool,
    /// The size that the last picture had, in units.
    size: Vec2,
}

/// Something that can be chosen, with where it is.
struct Spot {
    key: String,
    e: usize,
    rect: Rect,
}

impl Menus {
    /// Is there a badge of this name, in the project or ready-made?
    pub fn has_badge(&self, name: &str) -> bool {
        badge::READY.iter().any(|r| r.name == name)
            || crate::assets::plain_name(name)
                .is_ok_and(|n| self.root.join("badges").join(format!("{n}.json")).is_file())
    }
    pub fn new(root: &Path, theme: &str, pause: &str) -> Self {
        Self {
            root: root.into(),
            theme: theme.into(),
            pause: pause.into(),
            size: vec2(super::WIDE, super::HIGH),
            ..Default::default()
        }
    }

    /// The scene or its files have changed. What is open stays open, with its values.
    pub fn go_on(&mut self, old: &mut Menus) {
        for (k, v) in std::mem::take(&mut old.values) {
            self.values.entry(k).or_insert(v);
        }
        (self.settings, self.keys) = (
            std::mem::take(&mut old.settings),
            std::mem::take(&mut old.keys),
        );
        for o in old.open.drain(..).filter(Open::live) {
            if !self.is_open(&o.name) && self.show(&o.name).is_ok() {
                let new = self
                    .open
                    .iter_mut()
                    .find(|n| n.name == o.name)
                    .expect("it was just opened");
                (new.since, new.focus, new.scroll) = (o.since, o.focus, o.scroll);
            }
        }
        (self.last, self.by_keys) = (old.last, old.by_keys);
    }

    fn folder(&self) -> PathBuf {
        self.root.join("menus")
    }

    pub fn is_open(&self, name: &str) -> bool {
        self.open.iter().any(|o| o.name == name && o.live())
    }
    /// The names of everything that is open, the front one last.
    pub fn names(&self) -> Vec<&str> {
        self.open
            .iter()
            .filter(|o| o.live())
            .map(|o| o.name.as_str())
            .collect()
    }
    /// The menu in front, which takes the mouse and keys. Displays never do.
    fn front(&self) -> Option<usize> {
        self.open.iter().rposition(|o| o.s.menu && o.live())
    }
    pub fn has_menu(&self) -> bool {
        self.front().is_some()
    }
    /// The game stands still.
    pub fn pauses(&self) -> bool {
        self.open.iter().any(|o| o.s.pauses && o.s.menu && o.live())
    }
    pub fn is_writing(&self) -> bool {
        self.writing.is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
    /// When the next picture is wanted, if any.
    pub fn restless(&self) -> bool {
        self.dirty
            || !self.open.is_empty()
                && (self.moving || self.wake.is_some_and(|w| w <= Instant::now()))
    }

    /// Files of screens have changed. What is open stays open.
    pub fn read_again(&mut self) {
        self.known.clear();
        badge::play::forget();
        let folder = self.folder();
        for o in &mut self.open {
            if let Ok(s) = super::load(&folder, &o.name) {
                o.s = s;
                o.placed.clear();
            }
        }
        self.dirty = true;
    }

    /// Show a screen that is in no file, or not yet as it is now.
    pub fn show_this(&mut self, name: &str, s: Screen) {
        self.known.insert(name.into(), s);
        // It is there, so this can't fail.
        let _ = self.show(name);
    }

    /// Show a screen. One that is open already comes to the front.
    pub fn show(&mut self, name: &str) -> Result<(), String> {
        let s = match self.known.get(name) {
            Some(s) => s.clone(),
            None => {
                let s = super::load(&self.folder(), name)?;
                self.known.insert(name.into(), s.clone());
                s
            }
        };
        for (k, v) in &s.values {
            self.values.entry(k.clone()).or_insert_with(|| v.clone());
        }
        self.open.retain(|o| o.name != name);
        let place = if s.menu {
            self.open.len()
        } else {
            self.open
                .iter()
                .position(|o| o.s.menu)
                .unwrap_or(self.open.len())
        };
        if s.menu {
            (self.held, self.writing) = (None, None);
        }
        self.open.insert(
            place,
            Open {
                name: name.into(),
                s,
                since: None,
                closing: None,
                focus: None,
                scroll: HashMap::new(),
                lit: HashMap::new(),
                parts: HashMap::new(),
                badges: HashMap::new(),
                placed: vec![],
            },
        );
        self.dirty = true;
        Ok(())
    }

    pub fn hide(&mut self, name: &str) {
        for o in self.open.iter_mut().filter(|o| o.name == name && o.live()) {
            o.closing = Some(self.last.unwrap_or(0.0));
            self.dirty = true;
        }
        (self.held, self.writing) = (None, None);
    }
    /// All menus go, and displays stay.
    pub fn close(&mut self) {
        for n in self
            .open
            .iter()
            .filter(|o| o.s.menu)
            .map(|o| o.name.clone())
            .collect::<Vec<_>>()
        {
            self.hide(&n);
        }
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.known(None).get(name).map(|v| v.into_owned())
    }
    pub fn set(&mut self, name: &str, v: Value) {
        match name.strip_prefix("setting:") {
            Some(s) => {
                if self.settings.get(s) != Some(&v) {
                    self.settings.insert(s.into(), v.clone());
                    self.wishes.push(Wish::Setting(s.into(), v));
                    self.dirty = true;
                }
            }
            None => {
                if self.values.get(name) != Some(&v) {
                    self.values.insert(name.into(), v);
                    // Nobody sees values that nothing shows.
                    self.dirty |= !self.open.is_empty();
                }
            }
        }
    }

    /// A script changes an element, whether its screen is open or not.
    pub fn change(&mut self, screen: &str, id: &str, set: &Value) -> Result<(), String> {
        let old = match (
            self.open.iter().find(|o| o.name == screen),
            self.known.get(screen),
        ) {
            (Some(o), _) => o.s.clone(),
            (_, Some(s)) => s.clone(),
            _ => super::load(&self.folder(), screen)?,
        };
        let new = super::change(&old, &json!([{ "op": "update", "id": id, "set": set }]))?;
        if new != old {
            for o in self.open.iter_mut().filter(|o| o.name == screen) {
                o.s = new.clone();
                self.dirty = true;
            }
            self.known.insert(screen.into(), new);
        }
        Ok(())
    }

    fn known<'a>(&'a self, item: Option<(&'a Value, usize)>) -> Known<'a> {
        Known {
            values: &self.values,
            settings: &self.settings,
            keys: &self.keys,
            item,
        }
    }

    /// Everything in the front menu that can be chosen now.
    fn spots(&mut self) -> Vec<Spot> {
        let Some(i) = self.front() else { return vec![] };
        if self.open[i].placed.is_empty() {
            // Nobody has seen it yet, as in an engine without a window.
            let guess = |e: &Element, t: &str, _: f32| {
                vec2(t.chars().count() as f32, 1.28) * paint::usual_size(e) * vec2(0.5, 1.0)
            };
            let placed = layout::place(
                &self.open[i].s,
                self.size,
                &Places {
                    known: self.known(None),
                    scroll: &self.open[i].scroll,
                    force: &[],
                    measure: &guess,
                },
            );
            self.open[i].placed = placed;
        }
        let o = &self.open[i];
        let usable = |p: &&Placed| {
            let Some(e) = o.s.elements.get(p.e) else {
                return false;
            };
            e.pressable()
                && self
                    .known(p.item.as_ref().map(|(v, n)| (v, *n)))
                    .holds(&e.needs)
        };
        o.placed
            .iter()
            .filter(usable)
            .map(|p| Spot {
                key: p.key.clone(),
                e: p.e,
                rect: p.rect,
            })
            .collect()
    }

    /// Move through the front menu with keys or a gamepad. True if a menu has used it.
    pub fn navigate(&mut self, nav: Nav) -> bool {
        if self.catching.is_some() {
            return true;
        }
        let Some(front) = self.front() else {
            if nav == Nav::Pause && !self.pause.is_empty() && self.show(&self.pause.clone()).is_ok()
            {
                self.by_keys = true;
                return true;
            }
            return false;
        };
        if self.writing.is_some() {
            if matches!(nav, Nav::Accept | Nav::Back | Nav::Pause) {
                self.writing = None;
                self.dirty = true;
            }
            return true;
        }
        if matches!(nav, Nav::Back | Nav::Pause) {
            let back = self.open[front]
                .s
                .back
                .clone()
                .unwrap_or_else(|| vec![Do::Back]);
            if !back.is_empty() {
                self.sounds.push("cancel".into());
                self.perform(&back, None);
            }
            return true;
        }
        let first_time = !std::mem::replace(&mut self.by_keys, true);
        self.dirty = true;
        let spots = self.spots();
        let Some(now) = self.focused(&spots) else {
            return true;
        };
        // The first key only shows where one is.
        if first_time && self.open[front].focus.is_none() && nav != Nav::Accept {
            self.open[front].focus = Some(spots[now].key.clone());
            return true;
        }
        let kind = self.open[front].s.elements[spots[now].e].kind;
        let to = match nav {
            Nav::Accept => {
                let _ = self.press_key(&spots[now].key.clone(), None);
                return true;
            }
            Nav::Left | Nav::Right
                if matches!(kind, Kind::Slider | Kind::Choice | Kind::Switch) =>
            {
                self.adjust(
                    &spots[now].key.clone(),
                    if nav == Nav::Left { -1.0 } else { 1.0 },
                );
                return true;
            }
            Nav::Next => (now + 1) % spots.len(),
            Nav::Previous => (now + spots.len() - 1) % spots.len(),
            _ => nearest(&spots, now, nav),
        };
        if to != now {
            self.sounds.push("hover".into());
        }
        let key = spots[to].key.clone();
        self.reveal(front, &key);
        self.open[front].focus = Some(key);
        true
    }

    /// Where the focus is, or where it starts.
    fn focused(&self, spots: &[Spot]) -> Option<usize> {
        let o = &self.open[self.front()?];
        let at = o
            .focus
            .as_ref()
            .and_then(|f| spots.iter().position(|s| s.key == *f));
        at.or_else(|| spots.iter().position(|s| o.s.elements[s.e].first))
            .or(if spots.is_empty() { None } else { Some(0) })
    }

    /// Scroll so far that an element can be seen.
    fn reveal(&mut self, i: usize, key: &str) {
        let o = &mut self.open[i];
        let Some(p) = o.placed.iter().find(|p| p.key == key) else {
            return;
        };
        let Some(around) = p
            .scrolls
            .as_ref()
            .and_then(|s| o.placed.iter().find(|q| q.key == *s))
        else {
            return;
        };
        let (gap, old) = (16.0, o.scroll.get(&around.key).copied().unwrap_or(0.0));
        let by = (p.rect.bottom() + gap - around.rect.bottom()).max(0.0)
            + (p.rect.top() - gap - around.rect.top()).min(0.0);
        o.scroll
            .insert(around.key.clone(), (old + by).clamp(0.0, around.more));
    }

    /// Press an element by the name of its screen and its id, as an AI tool does. `value` is for sliders, choices and text fields.
    pub fn press(&mut self, id: &str, value: Option<Value>) -> Result<(), String> {
        let spots = self.spots();
        if self.front().is_none() {
            return Err(format!(
                "no menu is open. Open are: {}",
                if self.open.is_empty() {
                    "none".into()
                } else {
                    self.names().join(", ")
                }
            ));
        }
        if !spots.iter().any(|s| s.key == id) {
            return Err(format!(
                "'{id}' can't be pressed now. These can: {}",
                spots
                    .iter()
                    .map(|s| s.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        self.press_key(id, value)
    }

    fn element(&self, key: &str) -> Option<(usize, Element, Option<(Value, usize)>, Rect)> {
        let i = self.front()?;
        let o = &self.open[i];
        let p = o.placed.iter().find(|p| p.key == key)?;
        Some((i, o.s.elements.get(p.e)?.clone(), p.item.clone(), p.rect))
    }

    fn press_key(&mut self, key: &str, value: Option<Value>) -> Result<(), String> {
        let Some((i, e, item, _)) = self.element(key) else {
            return Err(format!("there is no '{key}'"));
        };
        self.open[i].focus = Some(key.into());
        self.dirty = true;
        let sound = match e.sound.as_str() {
            "" if e.kind == Kind::Button && e.style == super::Style::Main => "confirm",
            "" => "click",
            s => s,
        };
        if sound != "none" {
            self.sounds.push(sound.into());
        }
        match e.kind {
            Kind::Switch => {
                let old = self.get(&e.value).is_some_and(|v| truth(&v));
                self.player_sets(&e, value.unwrap_or(json!(!old)));
            }
            Kind::Choice => match value {
                Some(v) => {
                    let v = plain(&v);
                    if !e.options.iter().any(|o| paint::option(o).0 == v) {
                        return Err(format!("'{v}' is not one of {}", e.options.join(", ")));
                    }
                    self.player_sets(&e, read(&v));
                }
                None => self.choose(&e, 1),
            },
            Kind::Slider => match value {
                Some(v) => {
                    let most = self.known(None).number(&e.max).unwrap_or(1.0);
                    self.player_sets(
                        &e,
                        json!(number(&v).clamp(e.min as f64, most.max(e.min as f64))),
                    );
                }
                None => return Ok(()),
            },
            Kind::Input => match value {
                Some(v) => self.player_sets(&e, json!(plain(&v))),
                None => {
                    self.writing = Some(key.into());
                    return Ok(());
                }
            },
            _ => {}
        }
        self.tell(i, &e, &item);
        let does = e.does.clone();
        self.perform(&does, item.as_ref().map(|(v, n)| (v, *n)));
        Ok(())
    }

    fn tell(&mut self, i: usize, e: &Element, item: &Option<(Value, usize)>) {
        let mut m = Map::from_iter([
            ("screen".to_string(), json!(self.open[i].name)),
            ("id".to_string(), json!(e.id)),
        ]);
        if !e.value.is_empty() {
            m.insert("value".into(), self.get(&e.value).unwrap_or_default());
        }
        if let Some((v, n)) = item {
            m.insert("index".into(), json!(n));
            m.insert("item".into(), v.clone());
        }
        self.messages.push(("press".into(), Value::Object(m)));
    }

    /// The player changes a value, which scripts hear about.
    fn player_sets(&mut self, e: &Element, v: Value) {
        if e.value.is_empty() || self.get(&e.value).as_ref() == Some(&v) {
            return;
        }
        self.set(&e.value, v.clone());
        self.messages
            .push(("changed".into(), json!({ "name": e.value, "value": v })));
    }

    fn choose(&mut self, e: &Element, by: i32) {
        if e.options.is_empty() {
            return;
        }
        let now = self.get(&e.value).map(|v| plain(&v)).unwrap_or_default();
        let at = e
            .options
            .iter()
            .position(|o| paint::option(o).0 == now)
            .map_or(0, |i| {
                (i as i32 + by).rem_euclid(e.options.len() as i32) as usize
            });
        self.player_sets(e, read(paint::option(&e.options[at]).0));
    }

    /// Left or right on a slider, a choice or a switch.
    fn adjust(&mut self, key: &str, by: f32) {
        let Some((i, e, ..)) = self.element(key) else {
            return;
        };
        self.open[i].focus = Some(key.into());
        self.sounds.push("hover".into());
        match e.kind {
            Kind::Choice => self.choose(&e, by as i32),
            Kind::Switch => self.player_sets(&e, json!(by > 0.0)),
            _ => {
                let most = self.known(None).number(&e.max).unwrap_or(1.0);
                let step = if e.step > 0.0 {
                    e.step as f64
                } else {
                    (most - e.min as f64) / 20.0
                };
                let old = self.get(&e.value).map_or(0.0, |v| number(&v));
                let new = ((old / step).round() + by as f64) * step;
                self.player_sets(&e, json!(rounded(new.clamp(e.min as f64, most))));
            }
        }
    }

    /// Put a slider where the mouse is. `x` is in units.
    fn slide(&mut self, key: &str, x: f32) {
        let Some((_, e, _, rect)) = self.element(key) else {
            return;
        };
        let t = paint::track(&e, rect, 1.0);
        let most = self.known(None).number(&e.max).unwrap_or(1.0);
        let (least, part) = (
            e.min as f64,
            ((x - t.left()) / t.width()).clamp(0.0, 1.0) as f64,
        );
        let v = least + (most - least) * part;
        let step = if e.step > 0.0 {
            e.step as f64
        } else {
            (most - least) / 100.0
        };
        self.player_sets(
            &e,
            json!(rounded(((v / step).round() * step).clamp(least, most))),
        );
    }

    /// Do what a press or Escape does.
    pub fn perform(&mut self, does: &[Do], item: Option<(&Value, usize)>) {
        for d in does {
            let words = |s: &String| self.known(item).words(s);
            match d {
                Do::Open(n) | Do::Show(n) => {
                    let n = words(n);
                    if let Err(e) = self.show(&n) {
                        self.errors.push(e);
                    }
                }
                Do::Back => {
                    if let Some(i) = self.front() {
                        let n = self.open[i].name.clone();
                        self.hide(&n);
                    }
                }
                Do::Close => self.close(),
                Do::Hide(n) => self.hide(&words(n)),
                Do::Restart => self.wishes.push(Wish::Restart),
                Do::Quit => self.wishes.push(Wish::Quit),
                Do::Scene(n) => {
                    let n = words(n);
                    self.wishes.push(Wish::Scene(n));
                }
                Do::Send(n) => {
                    let n = words(n);
                    self.messages
                        .push((n, item.map_or(Value::Null, |(v, _)| v.clone())));
                }
                Do::Set(n, v) => {
                    let v = match v {
                        // A whole value as it is, such as an entry of a list.
                        Value::String(s)
                            if s.starts_with('{') && s.find('}') == Some(s.len() - 1) =>
                        {
                            self.known(item)
                                .get(&s[1..s.len() - 1])
                                .map_or(Value::Null, |v| v.into_owned())
                        }
                        Value::String(s) => json!(words(s)),
                        v => v.clone(),
                    };
                    self.set(&words(n), v);
                }
                Do::Add(n, v) => {
                    let n = words(n);
                    let old = self.get(&n).map_or(0.0, |v| number(&v));
                    self.set(&n, json!(rounded(old + v)));
                }
                Do::Flip(n) => {
                    let n = words(n);
                    let old = self.get(&n).is_some_and(|v| truth(&v));
                    self.set(&n, json!(!old));
                }
                Do::Save(n) => {
                    let n = words(n);
                    self.wishes.push(Wish::Save(n));
                }
                Do::Load(n) => {
                    let n = words(n);
                    self.wishes.push(Wish::Load(n));
                }
                Do::Bind(n) => {
                    let n = words(n);
                    self.catching = Some(n.clone());
                    self.wishes.push(Wish::Bind(n));
                }
                Do::Reset(what) => self.wishes.push(if what == "keys" {
                    Wish::ResetKeys
                } else {
                    Wish::ResetSettings
                }),
            }
        }
    }

    /// What the mouse and keyboard do to the menu in front. `area` is the whole game in points.
    fn touch(&mut self, hand: &Hand, area: Rect) {
        // The next click may be the new button for an action.
        if self.catching.is_some() {
            self.held = None;
            return;
        }
        let Some(front) = self.front() else { return };
        if let Some(key) = self.writing.clone() {
            if let Some((_, e, ..)) = self.element(&key) {
                let old = self.get(&e.value).map(|v| plain(&v)).unwrap_or_default();
                let most = self.known(None).number(&e.max).unwrap_or(40.0).max(1.0) as usize;
                let keep = old.chars().count().saturating_sub(hand.erase);
                let new: String = old
                    .chars()
                    .take(keep)
                    .chain(hand.text.chars().filter(|c| !c.is_control()))
                    .take(most)
                    .collect();
                if new != old {
                    self.player_sets(&e, json!(new));
                }
                self.dirty = true;
            }
            if hand.done {
                self.writing = None;
                if let Some((i, e, item, _)) = self.element(&key) {
                    self.tell(i, &e, &item);
                    self.perform(&e.does, item.as_ref().map(|(v, n)| (v, *n)));
                }
                return;
            }
        }
        let Some(at) = hand.at else { return };
        let (_, scale) = layout::field(area.size());
        let at = ((at - area.min) / scale).to_pos2();
        let spots = self.spots();
        let o = &self.open[front];
        let seen = |key: &str| {
            o.placed
                .iter()
                .find(|p| p.key == key)
                .is_some_and(|p| p.clip.contains(at))
        };
        let over = spots
            .iter()
            .rev()
            .find(|s| s.rect.contains(at) && seen(&s.key))
            .map(|s| s.key.clone());
        if hand.wheel != 0.0 {
            // The smallest one around the mouse.
            if let Some(p) = o
                .placed
                .iter()
                .rev()
                .find(|p| p.more > 0.0 && p.rect.contains(at))
            {
                let (key, more) = (p.key.clone(), p.more);
                let s = self.open[front].scroll.entry(key).or_insert(0.0);
                *s = (*s - hand.wheel).clamp(0.0, more);
                self.dirty = true;
            }
        }
        if hand.moved && self.held.is_none() {
            let o = &mut self.open[front];
            if over != o.focus || self.by_keys {
                if over.is_some() && over != o.focus {
                    self.sounds.push("hover".into());
                }
                // With the mouse, nothing is chosen that it isn't on.
                o.focus = over.clone();
                self.by_keys = false;
                self.dirty = true;
            }
        }
        if hand.pressed {
            (self.writing, self.by_keys, self.dirty) = (None, false, true);
            self.held = over.clone();
            self.open[front].focus = over.clone();
        }
        if let Some(key) = self.held.clone() {
            let slider = self.element(&key).is_some_and(|e| e.1.kind == Kind::Slider);
            if slider && (hand.pressed || hand.moved) && (hand.down || hand.pressed) {
                self.slide(&key, at.x);
            }
            if hand.released {
                (self.held, self.dirty) = (None, true);
                if over.as_ref() == Some(&key) && !slider {
                    match self.element(&key) {
                        // The arrow on the left goes back.
                        Some((_, e, _, r)) if e.kind == Kind::Choice => {
                            let middle = if e.text.is_empty() {
                                r.center().x
                            } else {
                                r.left() + r.width() * 0.625
                            };
                            if at.x < middle && (e.text.is_empty() || at.x > r.center().x) {
                                self.adjust(&key, -1.0)
                            } else {
                                drop(self.press_key(&key, None))
                            }
                        }
                        _ => drop(self.press_key(&key, None)),
                    }
                }
            }
        }
    }

    /// Draw everything that is open. `time` is in real seconds.
    pub fn draw(&mut self, p: &Painter, area: Rect, time: f64, hand: &Hand) {
        let dt = (time - self.last.unwrap_or(time)).clamp(0.0, 0.1) as f32;
        self.last = Some(time);
        self.touch(hand, area);
        self.dirty = false;
        self.moving = false;
        self.wake = None;
        let (size, scale) = layout::field(area.size());
        self.size = size;
        self.open
            .retain(|o| o.closing.is_none_or(|t| time - t < leaving(&o.s)));
        let front = self.front();
        let alone = front.filter(|i| self.open[*i].s.alone);
        let root = self.root.clone();
        for i in 0..self.open.len() {
            let o = &self.open[i];
            // Only the menu in front is there, and those that are just leaving.
            if o.live()
                && (o.s.menu && Some(i) != front || !o.s.menu && (alone.is_some() || self.filmed))
            {
                continue;
            }
            let skin = Skin::of(&o.s, &self.theme);
            let mut o = std::mem::replace(
                &mut self.open[i],
                Open {
                    name: String::new(),
                    s: Screen::default(),
                    since: None,
                    closing: None,
                    focus: None,
                    scroll: HashMap::new(),
                    lit: HashMap::new(),
                    parts: HashMap::new(),
                    badges: HashMap::new(),
                    placed: vec![],
                },
            );
            let since = *o.since.get_or_insert(time);
            let part = match o.closing {
                Some(t) => 1.0 - ((time - t) / leaving(&o.s).max(0.001)) as f32,
                None if o.s.seconds > 0.0 && !self.at_once => {
                    ((time - since) as f32 / o.s.seconds).min(1.0)
                }
                None => 1.0,
            };
            self.moving |= part < 1.0 || o.closing.is_some();
            let (alpha, away, big) = if o.closing.is_some() {
                (part.clamp(0.0, 1.0), Vec2::ZERO, 1.0)
            } else {
                paint::entering(o.s.enter, part)
            };
            let known = self.known(None);
            let measure =
                |e: &Element, t: &str, w: f32| paint::measure(p.ctx(), &root, &skin, e, t, w);
            o.placed = layout::place(
                &o.s,
                size,
                &Places {
                    known,
                    scroll: &o.scroll,
                    force: &[],
                    measure: &measure,
                },
            );
            let mut canvas = Canvas {
                p: p.clone(),
                origin: area.min,
                scale,
                skin,
                alpha,
                root: &root,
                time: time - since,
                wait: self.at_once,
            };
            canvas.behind(&o.s, area);
            canvas.scale = scale * big;
            canvas.origin = area.min + away * scale + area.size() * (1.0 - big) * 0.5;
            let focus = if Some(i) == front {
                self.focus_now(&o)
            } else {
                None
            };
            let mut moving = false;
            let mut wake: Option<f32> = None;
            let mut heard = vec![];
            for q in &o.placed {
                let e = &o.s.elements[q.e];
                let known = Known {
                    item: q.item.as_ref().map(|(v, n)| (v, *n)),
                    ..known
                };
                let mut now = Now {
                    chosen: self.by_keys && focus.as_ref() == Some(&q.key),
                    down: self.held.as_ref() == Some(&q.key),
                    ..Default::default()
                };
                if e.pressable() {
                    let on = focus.as_ref() == Some(&q.key) && known.holds(&e.needs);
                    now.lit = glide(&mut o.lit, &q.key, on as u8 as f32, dt * 14.0, &mut moving);
                    now.busy = self.writing.as_ref() == Some(&q.key)
                        || e.kind == Kind::Key
                            && self.catching.as_ref().is_some_and(|a| {
                                e.does
                                    .iter()
                                    .any(|d| matches!(d, Do::Bind(n) if known.words(n) == *a))
                            });
                    moving |= now.busy;
                }
                if matches!(e.kind, Kind::Bar | Kind::Ring | Kind::Slider | Kind::Switch) {
                    let want = share(e, &known);
                    let fresh = !o.parts.contains_key(&q.key);
                    let (shown, trail, wait) =
                        o.parts.entry(q.key.clone()).or_insert((want, want, 0.0));
                    if !fresh {
                        // A slider stays under the mouse.
                        let fast = if e.kind == Kind::Slider {
                            1.0
                        } else {
                            1.0 - (-dt * 14.0).exp()
                        };
                        *shown += (want - *shown) * fast;
                        if (want - *shown).abs() < 0.001 {
                            *shown = want;
                        }
                        if *trail <= *shown {
                            (*trail, *wait) = (*shown, 0.0);
                        } else {
                            *wait += dt;
                            if *wait > 0.45 {
                                *trail = (*trail - dt * 0.9).max(*shown);
                            }
                        }
                        moving |= *shown != want || *trail != *shown;
                    }
                    (now.part, now.trail) =
                        (*shown, if e.kind == Kind::Bar { *trail } else { 0.0 });
                } else if q.more > 0.0 {
                    now.part = o.scroll.get(&q.key).map_or(0.0, |s| s / q.more);
                }
                if e.kind == Kind::Badge && !self.at_once {
                    let (name, value) = (
                        known.words(&e.picture),
                        known.get(&e.value).map(|v| v.into_owned()),
                    );
                    let fresh = || Playing {
                        name: String::new(),
                        value: None,
                        plays: false,
                        began: None,
                        heard: -1.0,
                    };
                    let first = !o.badges.contains_key(&q.key);
                    let b = o.badges.entry(q.key.clone()).or_insert_with(fresh);
                    if first || b.name != name || b.value != value {
                        *b = Playing {
                            plays: e.play == super::Plays::Shown
                                || e.play == super::Plays::Change && !first,
                            name,
                            value,
                            ..fresh()
                        };
                    }
                    if let Some(found) = badge::play::find(p.ctx(), &root, &b.name) {
                        let fine = canvas.scale
                            * p.pixels_per_point()
                            * q.rect.width().min(q.rect.height())
                            / (badge::play::FIELD * 2.0);
                        if badge::play::pictures(p.ctx(), &found, fine, false).is_none() {
                            // It starts once it can be seen.
                            moving = true;
                            continue;
                        }
                        if b.plays {
                            let age = (time - *b.began.get_or_insert(time)) as f32;
                            heard.extend(found.sounds(b.heard, age));
                            b.heard = age;
                            now.age = Some(age);
                            moving |= found.busy(age);
                            if let Some(next) = found.next(age) {
                                wake = Some(wake.map_or(next, |w| w.min(next)));
                            }
                        }
                    }
                }
                moving |= e.moves != super::Moves::No;
                canvas.element(e, q, &known, &now);
            }
            self.moving |= moving;
            self.sounds.append(&mut heard);
            if let Some(w) = wake.map(|w| Instant::now() + Duration::from_secs_f32(w)) {
                self.wake = Some(self.wake.map_or(w, |o| o.min(w)));
            }
            self.open[i] = o;
        }
        self.dirty |= self.moving && self.open.iter().any(|o| o.closing.is_some());
    }

    fn focus_now(&self, o: &Open) -> Option<String> {
        if o.focus.is_some() || !self.by_keys {
            return o.focus.clone();
        }
        let can = |p: &&Placed| o.s.elements[p.e].pressable();
        o.placed
            .iter()
            .filter(can)
            .find(|p| o.s.elements[p.e].first)
            .or_else(|| o.placed.iter().find(can))
            .map(|p| p.key.clone())
    }

    /// What an AI tool gets to see: what is open, what it says and what can be pressed.
    pub fn about(&mut self) -> Value {
        let spots: Vec<String> = self.spots().into_iter().map(|s| s.key).collect();
        let front = self.front();
        let mut can = vec![];
        if let Some(i) = front {
            let o = &self.open[i];
            for key in &spots {
                let Some(p) = o.placed.iter().find(|p| p.key == *key) else {
                    continue;
                };
                let (e, k) = (
                    &o.s.elements[p.e],
                    self.known(p.item.as_ref().map(|(v, n)| (v, *n))),
                );
                let mut v = json!({ "id": key, "kind": e.kind, "text": k.words(&e.text) });
                if !e.value.is_empty() {
                    v["value"] = self.get(&e.value).unwrap_or_default();
                }
                if !e.options.is_empty() {
                    v["options"] = json!(e.options);
                }
                can.push(v);
            }
        }
        let chosen = front.and_then(|i| self.open[i].focus.clone());
        json!({ "open": self.names(), "menu": front.map(|i| self.open[i].name.clone()), "game_stands_still": self.pauses(), "can_be_pressed": can, "chosen": chosen, "values": self.told() })
    }
    /// The values of the game, without the long lists that the engine fills in.
    pub fn told(&self) -> Map<String, Value> {
        self.values
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "actions" | "saved_games"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

fn leaving(s: &Screen) -> f64 {
    (s.seconds as f64 * 0.6).min(0.25)
}

/// How full a bar is, from 0 to 1.
pub fn share(e: &Element, k: &Known) -> f32 {
    let v = k.number(&e.value).unwrap_or(0.0);
    if e.kind == Kind::Switch {
        return k.get(&e.value).is_some_and(|v| values::truth(&v)) as u8 as f32;
    }
    let most = k.number(&e.max).unwrap_or(1.0);
    let whole = most - e.min as f64;
    if whole <= 0.0 {
        0.0
    } else {
        (((v - e.min as f64) / whole) as f32).clamp(0.0, 1.0)
    }
}

fn glide(all: &mut HashMap<String, f32>, key: &str, want: f32, by: f32, moving: &mut bool) -> f32 {
    let now = all.get(key).copied().unwrap_or(0.0);
    if now == want {
        return now;
    }
    let new = if want > now {
        (now + by).min(want)
    } else {
        (now - by * 0.6).max(want)
    };
    *moving |= new != want;
    all.insert(key.into(), new);
    new
}

/// "3" is a number and "low" is a word.
fn read(text: &str) -> Value {
    serde_json::from_str(text)
        .ok()
        .filter(|v: &Value| v.is_number() || v.is_boolean())
        .unwrap_or_else(|| json!(text))
}

fn rounded(v: f64) -> f64 {
    (v * 1.0e4).round() / 1.0e4
}

/// The closest one in a direction. Above the first comes the last.
fn nearest(spots: &[Spot], now: usize, nav: Nav) -> usize {
    let from = spots[now].rect;
    let d = match nav {
        Nav::Up => vec2(0.0, -1.0),
        Nav::Down => vec2(0.0, 1.0),
        Nav::Left => vec2(-1.0, 0.0),
        _ => vec2(1.0, 0.0),
    };
    let across = |r: &Rect| {
        // No distance to the side as long as both overlap there.
        let (a, b, c, e) = if d.x == 0.0 {
            (from.left(), from.right(), r.left(), r.right())
        } else {
            (from.top(), from.bottom(), r.top(), r.bottom())
        };
        (c - b).max(a - e).max(0.0) + ((a + b) - (c + e)).abs() * 0.05
    };
    let along = |r: &Rect| (r.center() - from.center()).dot(d);
    let best = |f: &dyn Fn(&Rect) -> Option<f32>| {
        spots
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != now)
            .filter_map(|(i, s)| Some((i, f(&s.rect)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|b| b.0)
    };
    best(&|r| (along(r) > 4.0).then(|| along(r) + across(r) * 3.0))
        .or_else(|| {
            if d.x == 0.0 {
                best(&|r| (along(r) < -4.0).then(|| along(r) + across(r) * 3.0))
            } else {
                None
            }
        })
        .unwrap_or(now)
}

/// A whole screen as it looks at rest, for the designer and for pictures. Gives back where everything is.
#[allow(clippy::too_many_arguments)]
pub fn still(
    p: &Painter,
    area: Rect,
    s: &Screen,
    theme: &str,
    root: &Path,
    keys: &BTreeMap<String, String>,
    settings: &Values,
    force: &[String],
    time: f64,
) -> Vec<Placed> {
    let values = s.example_values();
    let skin = Skin::of(s, theme);
    let (size, scale) = layout::field(area.size());
    let known = Known {
        values: &values,
        settings,
        keys,
        item: None,
    };
    let none = HashMap::new();
    let measure = |e: &Element, t: &str, w: f32| paint::measure(p.ctx(), root, &skin, e, t, w);
    let placed = layout::place(
        s,
        size,
        &Places {
            known,
            scroll: &none,
            force,
            measure: &measure,
        },
    );
    let canvas = Canvas {
        p: p.clone(),
        origin: area.min,
        scale,
        skin,
        alpha: 1.0,
        root,
        time,
        wait: true,
    };
    canvas.behind(s, area);
    for q in &placed {
        let e = &s.elements[q.e];
        let known = Known {
            item: q.item.as_ref().map(|(v, n)| (v, *n)),
            ..known
        };
        let part = if matches!(e.kind, Kind::Bar | Kind::Ring | Kind::Slider | Kind::Switch) {
            share(e, &known)
        } else {
            0.0
        };
        canvas.element(
            e,
            q,
            &known,
            &Now {
                part,
                trail: part,
                ..Default::default()
            },
        );
    }
    placed
}

/// The place in points of something that is at `r` in units.
pub fn on_screen(area: Rect, r: Rect) -> Rect {
    let scale = layout::field(area.size()).1;
    Rect::from_min_size(area.min + r.min.to_vec2() * scale, r.size() * scale)
}

/// Words for keys and settings as a new player has them, for pictures without a game.
pub fn examples() -> (BTreeMap<String, String>, Values) {
    let c = crate::controls::Controls::default();
    let more = [
        ("crouch", "Ctrl"),
        ("reload", "R"),
        ("inventory", "I"),
        ("map", "M"),
        ("pause", "Esc"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()));
    let keys = more
        .into_iter()
        .chain(
            c.actions
                .iter()
                .map(|a| (a.name.clone(), c.words(&a.name, false, Default::default()))),
        )
        .collect();
    let settings = [
        ("volume", json!(0.8)),
        ("music_volume", json!(0.6)),
        ("mouse_speed", json!(1.0)),
        ("stick_speed", json!(1.0)),
        ("invert_look", json!(false)),
        ("rumble", json!(1.0)),
        ("quality", json!("high")),
        ("upscale", json!("off")),
        ("full_screen", json!(true)),
    ];
    (keys, settings.map(|(a, b)| (a.to_string(), b)).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn menus(screens: Value) -> Menus {
        let mut m = Menus::new(Path::new("no-project"), "clean", "pause");
        for (n, s) in screens.as_object().unwrap() {
            m.known.insert(n.clone(), crate::menu::read(s).unwrap());
        }
        m
    }
    fn example() -> Menus {
        menus(json!({
            "hud": { "elements": [{ "id": "life", "kind": "bar", "value": "health", "max": "100", "w": 300, "h": 20 }] },
            "pause": { "menu": true, "pauses": true, "seconds": 0, "elements": [
                { "id": "go", "kind": "button", "text": "Go on", "x": 100, "y": 100, "w": 300, "h": 60, "do": ["close"] },
                { "id": "more", "kind": "button", "text": "Settings", "x": 100, "y": 200, "w": 300, "h": 60, "do": ["open options"] },
                { "id": "buy", "kind": "button", "text": "Buy", "x": 500, "y": 200, "w": 300, "h": 60, "needs": "coins >= 5", "do": ["add coins -5", "send bought"] },
                { "id": "out", "kind": "button", "text": "Quit", "x": 100, "y": 300, "w": 300, "h": 60, "do": ["quit"] },
            ] },
            "options": { "menu": true, "seconds": 0, "elements": [
                { "id": "loud", "kind": "slider", "text": "Volume", "value": "setting:volume", "w": 600, "h": 50, "step": 0.1 },
                { "id": "mode", "kind": "choice", "y": 60, "w": 600, "h": 50, "value": "mode", "options": ["easy=Easy", "hard=Hard"] },
                { "id": "blood", "kind": "switch", "y": 120, "w": 600, "h": 50, "value": "tips" },
                { "id": "name", "kind": "input", "y": 180, "w": 600, "h": 50, "value": "name", "max": "5" },
                { "id": "list", "kind": "box", "x": 1000, "w": 300, "h": 100, "flow": "column", "scroll": true, "each": "slots" },
                { "id": "slot", "kind": "button", "in": "list", "h": 60, "text": "{name}", "do": ["load {name}"] },
            ] },
        }))
    }
    fn draw(m: &mut Menus, time: f64, hand: Hand) {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            m.draw(
                ui.painter(),
                Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)),
                time,
                &hand,
            )
        });
        out.textures_delta.clear();
    }

    #[test]
    fn menus_stack_and_lead_back() {
        let mut m = example();
        m.show("hud").unwrap();
        assert!(!m.has_menu() && !m.navigate(Nav::Down) && !m.navigate(Nav::Accept));
        assert!(m.navigate(Nav::Pause) && m.pauses());
        assert_eq!(m.names(), ["hud", "pause"]);
        m.navigate(Nav::Down);
        assert_eq!(m.open[1].focus.as_deref(), Some("more"));
        // What can't be bought is skipped, until there is enough money.
        m.navigate(Nav::Right);
        assert_eq!(m.open[1].focus.as_deref(), Some("more"));
        m.set("coins", json!(7));
        m.navigate(Nav::Right);
        m.navigate(Nav::Accept);
        assert_eq!(m.get("coins"), Some(json!(2.0)));
        assert_eq!(
            m.messages.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(),
            ["press", "bought"]
        );
        m.press("more", None).unwrap();
        assert_eq!(m.names(), ["hud", "pause", "options"]);
        assert!(m.pauses() && m.press("go", None).unwrap_err().contains("loud"));
        m.navigate(Nav::Back);
        assert_eq!(m.names(), ["hud", "pause"]);
        // Around the end to the other one.
        m.open[1].focus = Some("out".into());
        m.navigate(Nav::Down);
        assert_eq!(m.open[1].focus.as_deref(), Some("go"));
        m.press("out", None).unwrap();
        assert_eq!(m.wishes, [Wish::Quit]);
        m.press("go", None).unwrap();
        assert_eq!(m.names(), ["hud"]);
        draw(&mut m, 1.0, Hand::default());
        draw(&mut m, 2.0, Hand::default());
        assert_eq!(m.open.len(), 1);
    }

    #[test]
    fn everything_can_be_changed() {
        let mut m = example();
        m.settings.insert("volume".into(), json!(0.5));
        m.set(
            "slots",
            json!([{ "name": "a" }, { "name": "b" }, { "name": "c" }]),
        );
        m.show("options").unwrap();
        m.by_keys = true;
        m.navigate(Nav::Right);
        assert_eq!(m.settings["volume"], json!(0.6));
        assert_eq!(m.wishes, [Wish::Setting("volume".into(), json!(0.6))]);
        m.press("mode", None).unwrap();
        assert_eq!(m.get("mode"), Some(json!("easy")));
        m.press("mode", None).unwrap();
        assert_eq!(m.get("mode"), Some(json!("hard")));
        assert!(m.press("mode", Some(json!("other"))).is_err());
        m.press("blood", None).unwrap();
        assert_eq!(m.get("tips"), Some(json!(true)));
        m.press("name", None).unwrap();
        draw(
            &mut m,
            0.0,
            Hand {
                text: "Robinson".into(),
                ..Default::default()
            },
        );
        draw(
            &mut m,
            0.1,
            Hand {
                erase: 2,
                text: "!".into(),
                done: true,
                ..Default::default()
            },
        );
        assert_eq!(m.get("name"), Some(json!("Rob!")));
        m.press("slot#3", None).unwrap();
        assert_eq!(m.wishes.last(), Some(&Wish::Load("c".into())));
        assert_eq!(m.messages.last().unwrap().1["item"]["name"], "c");
    }

    #[test]
    fn the_mouse_presses_drags_and_scrolls() {
        let mut m = example();
        m.settings.insert("volume".into(), json!(0.5));
        m.set(
            "slots",
            json!([{ "name": "a" }, { "name": "b" }, { "name": "c" }]),
        );
        m.show("pause").unwrap();
        let at = |x: f32, y: f32| Hand {
            at: Some(pos2(x, y)),
            moved: true,
            ..Default::default()
        };
        draw(&mut m, 0.0, at(150.0, 220.0));
        draw(
            &mut m,
            0.1,
            Hand {
                pressed: true,
                down: true,
                ..at(150.0, 220.0)
            },
        );
        // Letting go somewhere else does nothing.
        draw(
            &mut m,
            0.2,
            Hand {
                released: true,
                ..at(900.0, 900.0)
            },
        );
        assert_eq!(m.names(), ["pause"]);
        draw(
            &mut m,
            0.3,
            Hand {
                pressed: true,
                down: true,
                ..at(150.0, 220.0)
            },
        );
        draw(
            &mut m,
            0.4,
            Hand {
                released: true,
                ..at(150.0, 220.0)
            },
        );
        assert_eq!(m.names(), ["pause", "options"]);
        let (_, e, _, r) = m
            .element("loud")
            .or_else(|| {
                draw(&mut m, 0.5, Hand::default());
                m.element("loud")
            })
            .unwrap();
        let t = paint::track(&e, r, 1.0);
        draw(
            &mut m,
            0.6,
            Hand {
                pressed: true,
                down: true,
                ..at(t.right(), t.center().y)
            },
        );
        assert_eq!(m.settings["volume"], json!(1.0));
        draw(
            &mut m,
            0.7,
            Hand {
                down: true,
                ..at(t.left() - 200.0, 900.0)
            },
        );
        assert_eq!(m.settings["volume"], json!(0.0));
        draw(
            &mut m,
            0.8,
            Hand {
                released: true,
                ..at(0.0, 900.0)
            },
        );
        draw(
            &mut m,
            0.9,
            Hand {
                wheel: -500.0,
                ..at(1100.0, 50.0)
            },
        );
        draw(
            &mut m,
            1.0,
            Hand {
                pressed: true,
                down: true,
                ..at(1100.0, 90.0)
            },
        );
        draw(
            &mut m,
            1.1,
            Hand {
                released: true,
                ..at(1100.0, 90.0)
            },
        );
        assert_eq!(m.wishes.last(), Some(&Wish::Load("c".into())));
        // With keys, what is chosen comes into view again.
        m.navigate(Nav::Up);
        m.navigate(Nav::Up);
        assert!(
            m.open[1].scroll["list"] < 1.0,
            "{:?} {:?}",
            m.open[1].scroll,
            m.open[1].focus
        );
    }

    #[test]
    fn bars_follow_and_then_rest() {
        let mut m = example();
        m.set("health", json!(100));
        m.show("hud").unwrap();
        draw(&mut m, 0.0, Hand::default());
        draw(&mut m, 1.0, Hand::default());
        assert!(!m.restless());
        m.set("health", json!(100));
        assert!(!m.restless(), "the same value is no news");
        m.set("health", json!(40));
        assert!(m.restless());
        draw(&mut m, 1.02, Hand::default());
        let (shown, trail, _) = m.open[0].parts["life"];
        assert!(shown < 0.9 && shown > 0.5 && trail > 0.9);
        for i in 0..200 {
            draw(&mut m, 1.1 + i as f64 * 0.016, Hand::default());
        }
        assert_eq!(m.open[0].parts["life"].0, 0.4);
        assert!(!m.restless());
    }

    #[test]
    fn scripts_change_elements_and_a_new_scene_keeps_what_is_open() {
        let mut m = example();
        m.show("hud").unwrap();
        m.show("pause").unwrap();
        m.change("pause", "go", &json!({ "text": "Weiter", "do": null }))
            .unwrap();
        assert!(m.change("pause", "nope", &json!({})).is_err());
        m.set("health", json!(12));
        let mut new = example();
        new.go_on(&mut m);
        assert_eq!(new.names(), ["hud", "pause"]);
        assert_eq!(new.get("health"), Some(json!(12)));
        assert_eq!(new.about()["can_be_pressed"][0]["text"], "Go on");
    }
}

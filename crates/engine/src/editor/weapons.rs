//! The page for what weapons wear: skins in the player's hands with a timeline of everything they do, charms on a turntable, and voices.
//! The game itself runs on the stage, see `arms/show.rs`.

mod shape;

use super::stage::Back;
use super::widgets::{self as w, Kind, ORANGE, Palette, icon, look, round, spoken};
use super::{Action, Editor, Facts};
use crate::arms::charm::{self, Charm, Solid};
use crate::arms::show::{Held, Show};
use crate::arms::skin::{self, Cue, Key as At, MOMENTS, Moment, Piece, SHAPES, SPOTS, Skin};
use crate::arms::{self, tools};
use crate::doc::Doc;
use crate::kept::{Kept, Store};
use crate::living::{KINDS, KNOBS, Layer, MAX_LAYERS, PAINTS, Paint};
use crate::scene::{Material, Rgb};
use crate::voice::{Line, USUAL, Voice};
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use railshot_front::home::Desk;
use std::sync::Arc;

const ROW: f32 = 25.0;
const BULLET: &str = "M4 9h12l4 3-4 3H4zM8 9v6";
const DIAMOND: &str = "M12 4l8 8-8 8-8-8z";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tab {
    Skins,
    Charms,
    Voices,
}

/// A row of the timeline.
#[derive(Clone, Debug, PartialEq)]
enum Track {
    Weapon,
    Body,
    Magazine,
    Action,
    Left,
    /// One added part, or all of them.
    Piece(String),
    Light,
    Reveal,
    Cues,
}
impl Track {
    fn name(&self, s: &Skin) -> String {
        match self {
            Self::Weapon => "Weapon, hands".into(),
            Self::Body => "Weapon alone".into(),
            Self::Magazine => "Magazine".into(),
            Self::Action => "Moving part".into(),
            Self::Left => "Left hand".into(),
            Self::Piece(n) if n == "all" => "All added parts".into(),
            Self::Piece(n) => format!(
                "{n}: {}",
                n.parse()
                    .ok()
                    .and_then(|i: usize| s.pieces.get(i))
                    .map_or("part", |p| &p.shape)
            ),
            Self::Light => "Light".into(),
            Self::Reveal => "Appearing".into(),
            Self::Cues => "Effects, sounds".into(),
        }
    }
    fn about(&self) -> &'static str {
        match self {
            Self::Weapon => "Moves the weapon together with the hands",
            Self::Body => "Moves the weapon in the hands, as for a spin",
            Self::Magazine => "Moves the magazine by itself",
            Self::Action => "Moves the slide, the bolt or a loose handle",
            Self::Left => "Moves the left hand alone, such as to take the magazine",
            Self::Piece(_) => "Moves what the skin adds. Move goes the way each part points",
            Self::Light => "How much brighter the patterns shine",
            Self::Reveal => "How much of the skin has appeared, from the grip to the muzzle",
            Self::Cues => "What can be heard and seen at a moment",
        }
    }
    fn tone(&self) -> Color32 {
        match self {
            Self::Weapon | Self::Body => w::BLUE,
            Self::Magazine | Self::Action | Self::Left => w::LEAF,
            Self::Piece(_) => Color32::from_rgb(0x9a, 0x74, 0xf2),
            Self::Light | Self::Reveal => Color32::from_rgb(0xe6, 0xa4, 0x2a),
            Self::Cues => w::RED,
        }
    }
    fn keys<'a>(&self, m: &'a mut Moment) -> Option<&'a mut Vec<At>> {
        Some(match self {
            Self::Weapon => &mut m.weapon,
            Self::Body => &mut m.body,
            Self::Magazine => &mut m.magazine,
            Self::Action => &mut m.action,
            Self::Left => &mut m.left,
            Self::Piece(n) => m.pieces.entry(n.clone()).or_default(),
            _ => return None,
        })
    }
    fn line<'a>(&self, m: &'a mut Moment) -> Option<&'a mut Vec<[f32; 2]>> {
        match self {
            Self::Light => Some(&mut m.light),
            Self::Reveal => Some(&mut m.reveal),
            _ => None,
        }
    }
    fn times(&self, m: &Moment) -> Vec<f32> {
        let of = |k: &Vec<At>| k.iter().map(|k| k.at).collect();
        match self {
            Self::Weapon => of(&m.weapon),
            Self::Body => of(&m.body),
            Self::Magazine => of(&m.magazine),
            Self::Action => of(&m.action),
            Self::Left => of(&m.left),
            Self::Piece(n) => m.pieces.get(n).map(of).unwrap_or_default(),
            Self::Light => m.light.iter().map(|l| l[0]).collect(),
            Self::Reveal => m.reveal.iter().map(|l| l[0]).collect(),
            Self::Cues => m.cues.iter().map(|c| c.at).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Pull {
    Head,
    End,
    Key(Track, usize),
}

pub struct Page {
    tab: Tab,
    skin: String,
    charm: String,
    voice: String,
    /// What the skin is seen on, and what hangs on it.
    weapon: String,
    hangs: String,
    moment: String,
    clock: f32,
    playing: bool,
    again: bool,
    speed: f32,
    back: Back,
    near: f32,
    chosen: Option<(Track, usize)>,
    pull: Option<Pull>,
    /// Seconds from the left to the right of the timeline. They stay while something is pulled.
    span: f32,
    find: String,
    rename: Option<String>,
    /// The skin that is on the stage.
    shown: Option<Arc<Skin>>,
    /// What the last seconds on the stage sounded like.
    heard: Vec<(String, f32)>,
    wrong: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            tab: Tab::Skins,
            skin: "night-orrery".into(),
            charm: "little-ghost".into(),
            voice: "pocket-robot".into(),
            weapon: "rifle".into(),
            hangs: String::new(),
            moment: "look".into(),
            clock: 0.0,
            playing: true,
            again: true,
            speed: 1.0,
            back: Back::Studio,
            near: 0.85,
            chosen: None,
            pull: None,
            span: 2.0,
            find: String::new(),
            rename: None,
            shown: None,
            heard: vec![],
            wrong: None,
        }
    }
}

impl Page {
    /// Each part of the page in turn, for the test that presses everything.
    #[cfg(test)]
    pub fn choose_any(&mut self, n: usize) {
        self.tab = [Tab::Skins, Tab::Charms, Tab::Skins, Tab::Voices][n % 4];
        self.moment = MOMENTS[n % MOMENTS.len()].0.into();
        self.chosen = [
            Some((Track::Weapon, 0)),
            Some((Track::Cues, 0)),
            Some((Track::Light, 0)),
            None,
        ][n / 2 % 4]
            .clone();
    }
}

/// Its name, whether it is the project's own, and three colours that stand for it.
struct Card {
    name: String,
    about: String,
    own: bool,
    colours: [Rgb; 3],
}

impl Editor {
    /// Time goes on for the weapon on the stage.
    pub(super) fn weapons_step(&mut self, dt: f32, doc: &Doc) {
        let p = &mut self.weapons;
        let (Some(show), Some(s)) = (&mut self.stage.hands, &p.shown) else {
            return;
        };
        let long = skin::length(s, &p.moment);
        if p.playing {
            p.clock += dt * p.speed;
            if p.clock > long + if p.again { 0.4 } else { 0.0 } {
                if p.again {
                    p.clock = 0.0;
                } else {
                    (p.clock, p.playing) = (long, false);
                }
            }
        }
        if show.moment != p.moment {
            show.begin(doc, &p.moment, p.clock);
        } else if show.clock != p.clock {
            let heard = show.go_to(doc, p.clock);
            if p.playing {
                p.heard.extend(heard);
            }
        }
        self.stage.near += (p.near - self.stage.near) * (1.0 - (-dt * 11.0).exp());
        self.stage.effects = show.effects();
    }

    pub(super) fn weapons_keys(&mut self, ui: &Ui, doc: &mut Doc) {
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            self.gear_undo(doc, true);
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            self.gear_undo(doc, false);
        }
        if hit(Modifiers::NONE, Key::Space) {
            self.weapons.playing = !self.weapons.playing;
        }
        if (hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace))
            && let Some(s) = doc
                .skins
                .get(&self.weapons.skin)
                .filter(|_| self.weapons.tab == Tab::Skins)
        {
            let mut s = (*s).clone();
            if self.drop_key(&mut s) {
                doc.skins.edit(&self.weapons.skin, s);
            }
        }
    }

    fn gear_undo(&mut self, doc: &mut Doc, again: bool) {
        let p = &mut self.weapons;
        let done = match p.tab {
            Tab::Skins => doc.skins.undo(&p.skin, again),
            Tab::Charms => doc.charms.undo(&p.charm, again),
            Tab::Voices => doc.voices.undo(&p.voice, again),
        };
        p.wrong = done.err();
    }

    /// Nothing of this page is needed any longer.
    pub(super) fn leave_weapons(&mut self, doc: &mut Doc) {
        let p = &mut self.weapons;
        let _ = (
            doc.skins.commit(&p.skin),
            doc.charms.commit(&p.charm),
            doc.voices.commit(&p.voice),
        );
        (p.shown, self.stage.hands, p.pull) = (None, None, None);
        if let Err(e) = doc.gear_changed() {
            eprintln!("{e}");
        }
        self.stage.anew();
    }

    pub(super) fn weapons_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let wide = if body.width() > 1000.0 { 244.0 } else { 160.0 };
        let left = Rect::from_min_max(
            body.min + Vec2::splat(14.0),
            pos2(body.left() + 14.0 + wide, body.bottom() - 14.0),
        );
        let right = Rect::from_min_max(
            pos2(body.right() - 358.0, body.top() + 14.0),
            body.max - Vec2::splat(14.0),
        );
        self.stage.beside =
            ((left.right() - body.left()) - (body.right() - right.left())) * 0.5 / body.height();
        let busy = ui.ctx().input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        match self.weapons.tab {
            Tab::Skins => self.skins_tab(ui, body, (left, right), doc, busy, actions),
            Tab::Charms => self.charms_tab(ui, body, right, doc, busy, actions),
            Tab::Voices => self.voices_tab(ui, body, (left, right), doc, busy, actions),
        }
        self.gear_cards(ui, left, doc);
        match self.weapons.tab {
            Tab::Skins => self.gear_head(ui, head, doc, actions, |d| &mut d.skins),
            Tab::Charms => self.gear_head(ui, head, doc, actions, |d| &mut d.charms),
            Tab::Voices => self.gear_head(ui, head, doc, actions, |d| &mut d.voices),
        }
        for (name, volume) in std::mem::take(&mut self.weapons.heard) {
            actions.push(Action::Hear(name, volume));
        }
        if let Some(e) = self.weapons.wrong.take() {
            actions.push(Action::Note(format!("That can't be done: {e}")));
        }
    }

    // What all three have in common

    fn open_gear(&mut self, name: &str) {
        let p = &mut self.weapons;
        let now = match p.tab {
            Tab::Skins => &mut p.skin,
            Tab::Charms => &mut p.charm,
            Tab::Voices => &mut p.voice,
        };
        *now = name.into();
        (p.chosen, p.rename, p.clock, p.playing) = (None, None, 0.0, true);
    }

    fn gear_name(&self) -> String {
        let p = &self.weapons;
        match p.tab {
            Tab::Skins => &p.skin,
            Tab::Charms => &p.charm,
            Tab::Voices => &p.voice,
        }
        .clone()
    }

    fn gear_cards(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let inside = r.shrink2(vec2(12.0, 12.0));
        let top = ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(inside.min, vec2(inside.width(), 120.0))),
            |ui| {
                w::choice(
                    ui,
                    &c,
                    "",
                    &mut self.weapons.tab,
                    &[
                        (Tab::Skins, "Skins"),
                        (Tab::Charms, "Charms"),
                        (Tab::Voices, "Voices"),
                    ],
                )
            },
        );
        if top.inner {
            (self.weapons.chosen, self.weapons.rename) = (None, None);
            self.weapons.find.clear();
        }
        let y = top.response.rect.bottom() + 8.0;
        w::field(
            ui,
            &c,
            Rect::from_min_size(pos2(inside.left(), y), vec2(inside.width(), 38.0)),
            &mut self.weapons.find,
            "Find one",
            Some(icon::SEARCH),
        );
        let words = self.weapons.find.trim().to_lowercase();
        let grey = [Rgb::hex(0x4a4c55), Rgb::hex(0xd8d8dc), Rgb::hex(0xff7a2a)];
        fn cards<T: Kept>(
            s: &Store<T>,
            about: impl Fn(&T) -> String,
            colours: impl Fn(&T) -> [Rgb; 3],
        ) -> Vec<Card> {
            s.names()
                .into_iter()
                .filter_map(|n| Some((s.get(&n)?, n)))
                .map(|(t, name)| Card {
                    about: about(&t),
                    colours: colours(&t),
                    own: s.is_own(&name),
                    name,
                })
                .collect()
        }
        let all = match self.weapons.tab {
            Tab::Skins => cards(&doc.skins, |s| s.about.clone(), skin::colors),
            Tab::Charms => cards(
                &doc.charms,
                |s| s.about.clone(),
                |s| {
                    let of = |n: &str, or: usize| s.paints.get(n).map_or(grey[or], |p| p.color);
                    [of("main", 0), of("accent", 1), of("second", 2)]
                },
            ),
            Tab::Voices => cards(&doc.voices, |v| v.about.clone(), |_| grey),
        };
        let all: Vec<Card> = all
            .into_iter()
            .filter(|a| {
                words.is_empty()
                    || a.name.replace('-', " ").contains(&words)
                    || a.about.to_lowercase().contains(&words)
            })
            .collect();
        let now = self.gear_name();
        let place = Rect::from_min_max(pos2(inside.left(), y + 48.0), r.max - vec2(6.0, 10.0));
        let mut open = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical()
                .id_salt(("gear", self.weapons.tab as u8))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let room = ui.available_width() - 8.0;
                    let n = if room > 180.0 { 2 } else { 1 };
                    let side = (room - 8.0 * (n - 1) as f32) / n as f32;
                    let high = side * 0.62;
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(room, (all.len() + 1).div_ceil(n) as f32 * (high + 32.0)),
                        Sense::hover(),
                    );
                    let at = |i: usize| {
                        Rect::from_min_size(
                            whole.min
                                + vec2(
                                    (i % n) as f32 * (side + 8.0),
                                    (i / n) as f32 * (high + 32.0),
                                ),
                            vec2(side, high + 24.0),
                        )
                    };
                    if w::card(
                        ui,
                        &c,
                        at(0),
                        "New",
                        None,
                        icon::PLUS,
                        false,
                        Sense::click(),
                    )
                    .on_hover_text("One of your own, beginning with this one")
                    .clicked()
                    {
                        open = Some(None);
                    }
                    for (i, one) in all.iter().enumerate() {
                        let q = at(i + 1);
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let a = w::card(
                            ui,
                            &c,
                            q,
                            &spoken(&one.name),
                            None,
                            "",
                            one.name == now,
                            Sense::click(),
                        );
                        let r = Rect::from_min_max(q.min, pos2(q.right(), q.bottom() - 24.0));
                        swatch(ui.painter(), r, one, self.weapons.tab);
                        if one.own {
                            ui.painter().circle(
                                r.left_top() + vec2(13.0, 13.0),
                                4.0,
                                ORANGE,
                                Stroke::new(1.5, c.panel),
                            );
                        }
                        let ring = if one.name == now {
                            1.0
                        } else {
                            look::lit(ui, &a) * 0.55
                        };
                        if ring > 0.0 {
                            ui.painter().rect_stroke(
                                r,
                                round(14.0),
                                Stroke::new(3.0, ORANGE.gamma_multiply(ring)),
                                StrokeKind::Inside,
                            );
                        }
                        if a.on_hover_ui(|ui| w::tip(ui, &c, &one.about)).clicked() {
                            open = Some(Some(one.name.clone()));
                        }
                    }
                });
        });
        match open {
            Some(Some(name)) => self.open_gear(&name),
            Some(None) => {
                fn copy<T: Kept>(
                    s: &mut Store<T>,
                    now: &str,
                    like: &str,
                ) -> Result<String, String> {
                    let name = s.free_name(like);
                    let one = s.get(now).map(|t| (*t).clone()).unwrap_or_default();
                    s.save(&name, one).map(|()| name)
                }
                let made = match self.weapons.tab {
                    Tab::Skins => copy(&mut doc.skins, &now, "my-skin"),
                    Tab::Charms => copy(&mut doc.charms, &now, "my-charm"),
                    Tab::Voices => copy(&mut doc.voices, &now, "my-voice"),
                };
                match made {
                    Ok(name) => self.open_gear(&name),
                    Err(e) => self.weapons.wrong = Some(e),
                }
            }
            None => {}
        }
    }

    /// The name, and what can be done with the whole of it.
    fn gear_head<T: Kept>(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Action>,
        of: impl Fn(&mut Doc) -> &mut Store<T>,
    ) {
        let (c, y, name) = (self.colours, head.center().y, self.gear_name());
        let r = Rect::from_min_max(
            pos2(head.right() - 92.0, y - 23.0),
            pos2(head.right(), y + 23.0),
        );
        ui.painter().rect_filled(r, round(23.0), c.panel);
        let (back, again) = of(doc).can(&name);
        for (i, (words, keys, path, can)) in [
            ("Undo", "Ctrl Z", icon::UNDO, back),
            ("Redo", "Ctrl Y", icon::REDO, again),
        ]
        .into_iter()
        .enumerate()
        {
            if w::tool_if(
                ui,
                &c,
                pos2(r.left() + 25.0 + i as f32 * 42.0, y),
                words,
                keys,
                path,
                can,
            ) {
                self.gear_undo(doc, i == 1);
            }
        }
        let (a, q) = look::pill(
            ui,
            &c,
            pos2(r.left() - 10.0, y - 21.0),
            true,
            42.0,
            Kind::Hot,
            Some(icon::PLUS),
            "Give to player",
        );
        if a.on_hover_text("The player of the open scene gets it with every weapon they carry")
            .clicked()
        {
            let what = match self.weapons.tab {
                Tab::Skins => "skin",
                Tab::Charms => "charm",
                Tab::Voices => "voice",
            };
            match give(doc, what, &name, &self.weapons.weapon) {
                Ok(()) => {
                    self.next_desk = Some(Desk::Scene);
                    actions.push(Action::Note(format!(
                        "The player has {} now. Press Play to try it",
                        spoken(&name)
                    )));
                }
                Err(e) => actions.push(Action::Note(e)),
            }
        }
        let x = head.left();
        if let Some(t) = &mut self.weapons.rename {
            let f = Rect::from_min_size(pos2(x, y - 20.0), vec2(220.0, 40.0));
            let a = w::field(
                ui,
                &Palette { fill: c.panel, ..c },
                f,
                t,
                "Another name",
                None,
            );
            if !a.has_focus() && !a.lost_focus() {
                a.request_focus();
            }
            if a.lost_focus() {
                let new = crate::surface::tidy_name(t.trim());
                let keep = !ui.input(|i| i.key_pressed(Key::Escape));
                self.weapons.rename = None;
                if keep && !new.is_empty() && new != name {
                    let s = of(doc);
                    let done = match s.get(&name) {
                        _ if s.get(&new).is_some() => {
                            Err(format!("there is already one called {}", spoken(&new)))
                        }
                        Some(one) => s.save(&new, (*one).clone()),
                        None => Ok(()),
                    };
                    match done {
                        // The old one stays, because scenes may name it.
                        Ok(()) => self.open_gear(&new),
                        Err(e) => actions.push(Action::Note(e)),
                    }
                }
            }
            return;
        }
        let own = of(doc).is_own(&name);
        let g = look::galley(
            ui.painter(),
            &spoken(&name),
            21.0,
            650.0,
            c.ink,
            (q.left() - x - 120.0).max(60.0),
        );
        let title = Rect::from_min_size(pos2(x, y - g.size().y * 0.5), g.size());
        ui.painter().galley(title.min, g, c.ink);
        let mut x = title.right() + 8.0;
        if own {
            let t = look::text(
                ui.painter(),
                pos2(x + 11.0, y + 1.0),
                Align2::LEFT_CENTER,
                "Yours",
                12.5,
                600.0,
                w::warm(&c),
            );
            ui.painter().rect_stroke(
                t.expand2(vec2(9.0, 4.0)),
                round(12.0),
                Stroke::new(1.0, ORANGE.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
            x = t.right() + 15.0;
        }
        let more = look::tap(
            ui,
            "More about it",
            Rect::from_center_size(pos2(x + 17.0, y), Vec2::splat(34.0)),
        );
        ui.painter().rect_filled(
            more.rect,
            round(17.0),
            c.ink.gamma_multiply(0.08 * look::lit(ui, &more)),
        );
        look::icon(
            ui.painter(),
            icon::MORE,
            more.rect.center(),
            18.0,
            2.8,
            c.ink,
        );
        w::menu(&c, &more, 250.0, |ui| {
            if w::row(
                ui,
                &c,
                "Copy under another name",
                Some(icon::COPY),
                "",
                "",
                false,
            ) {
                self.weapons.rename = Some(name.clone());
            }
            if own {
                let ready = T::ready().iter().any(|r| r.0 == name);
                let (words, path) = if ready {
                    ("Back to the original", icon::AGAIN)
                } else {
                    ("Delete it", icon::TRASH)
                };
                if w::row(
                    ui,
                    &c,
                    words,
                    Some(path),
                    "",
                    "It can be brought back with undo",
                    false,
                ) {
                    actions.push(Action::Note(of(doc).remove(&name).map_or_else(
                        |e| e,
                        |()| {
                            format!(
                                "{} is {}",
                                spoken(&name),
                                if ready {
                                    "as it came with the engine"
                                } else {
                                    "gone"
                                }
                            )
                        },
                    )));
                }
            }
        });
    }

    // Skins

    fn skins_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        (left, right): (Rect, Rect),
        doc: &mut Doc,
        busy: bool,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        if doc.skins.get(&self.weapons.skin).is_none() {
            self.open_gear("night-orrery");
        }
        let name = self.weapons.skin.clone();
        // What was let go of is written down, and may need new models.
        if !busy {
            if let Err(e) = doc.skins.commit(&name) {
                self.weapons.wrong = Some(e);
            }
            self.skin_on_stage(doc);
        }
        let Some(old) = doc.skins.get(&name) else {
            return;
        };
        let mut s = (*old).clone();
        let rows = self.tracks(&s);
        let tall = (118.0 + ROW * rows.len() as f32).min((body.height() * 0.46).max(190.0));
        let time = Rect::from_min_max(
            pos2(left.right() + 14.0, body.bottom() - 14.0 - tall),
            pos2(right.left() - 14.0, body.bottom() - 14.0),
        );
        self.stage.above = (body.bottom() - time.top()) * 0.5 / body.height();
        let a = ui.interact(body, ui.scope_id().with("hands"), Sense::hover());
        if a.hovered() {
            let by = ui.input(|i| i.smooth_scroll_delta().y) * 0.0022;
            self.weapons.near = (self.weapons.near * by.exp()).clamp(0.7, 5.0);
        }
        self.hands_words(
            ui,
            Rect::from_min_max(
                pos2(time.left(), body.top() + 14.0),
                pos2(time.right(), time.top()),
            ),
            &s,
            doc,
        );
        self.moment_line(ui, time, &mut s, rows);
        w::float(ui, &c, right, 24.0);
        w::column(ui, "skin settings", right.shrink2(vec2(12.0, 10.0)), |ui| {
            ui.push_id(name.clone(), |ui| {
                self.key_settings(ui, doc, &mut s);
                skin_settings(ui, &c, doc, &mut s, actions);
            });
        });
        self.badge_of(ui, pos2(time.right() - 64.0, body.top() + 128.0), doc, &s);
        if s != *old {
            // Empty lists are left by looking at a row.
            s.moments
                .values_mut()
                .for_each(|m| m.pieces.retain(|_, k| !k.is_empty()));
            match s.check() {
                Ok(()) if s != *old => {
                    let same = s.same_look(&old);
                    if let Some(show) = self.stage.hands.as_mut().filter(|_| same) {
                        show.retune(doc, &s);
                    }
                    doc.skins.edit(&name, s.clone());
                    if same {
                        self.weapons.shown = doc.skins.get(&name);
                    }
                }
                Ok(()) => {}
                Err(e) => self.weapons.wrong = Some(e),
            }
        }
    }

    /// Put the chosen skin into the hands, unless it is there.
    fn skin_on_stage(&mut self, doc: &mut Doc) {
        let p = &mut self.weapons;
        let held = Held {
            weapon: p.weapon.clone(),
            skin: p.skin.clone(),
            charm: p.hangs.clone(),
        };
        let now = doc.skins.get(&p.skin);
        let same = self
            .stage
            .hands
            .as_ref()
            .is_some_and(|s| s.held == held && s.back == p.back)
            && match (&now, &p.shown) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            };
        if same {
            return;
        }
        // Models can only change while nobody else holds them.
        self.stage.hands = None;
        p.shown = now;
        let made = doc
            .gear_changed()
            .and_then(|()| Show::new(doc, held, &p.moment, p.back));
        match made {
            Ok(mut s) => {
                s.go_on(p.clock);
                self.stage.present(s);
            }
            Err(e) => p.wrong = Some(e),
        }
    }

    /// What is in the hands and where, above the picture.
    fn hands_words(&mut self, ui: &mut Ui, r: Rect, s: &Skin, doc: &Doc) {
        let c = self.colours;
        let p = ui.painter().clone();
        let (ink, soft) = if self.weapons.back == Back::Day {
            (Color32::from_gray(0x14), Color32::from_gray(0x30))
        } else {
            (Color32::WHITE, Color32::from_gray(0xc8))
        };
        let room = (r.width() - 190.0).max(120.0);
        let t = look::lines(
            &p,
            r.min + vec2(4.0, 4.0),
            Align2::LEFT_TOP,
            &s.about,
            14.5,
            450.0,
            ink,
            room,
        );
        let wrong = tools::missing(doc, s);
        if let Some(e) = wrong.first() {
            look::lines(
                &p,
                pos2(t.left(), t.bottom() + 6.0),
                Align2::LEFT_TOP,
                e,
                13.0,
                550.0,
                ORANGE,
                room,
            );
        } else {
            look::text(
                &p,
                pos2(t.left(), t.bottom() + 14.0),
                Align2::LEFT_CENTER,
                "Roll the mouse wheel to look closer",
                12.5,
                450.0,
                soft,
            );
        }
        let q = Rect::from_min_size(pos2(r.right() - 130.0, r.top()), vec2(130.0, 46.0));
        w::float(ui, &c, q, 23.0);
        for (i, (name, path, b)) in [
            ("Dark room", icon::CUBE, Back::Studio),
            ("Night", icon::MOON, Back::Night),
            ("Day", icon::SUN, Back::Day),
        ]
        .into_iter()
        .enumerate()
        {
            if w::tool(
                ui,
                &c,
                pos2(q.left() + 25.0 + i as f32 * 40.0, q.center().y),
                name,
                "",
                path,
                self.weapons.back == b,
            ) {
                self.weapons.back = b;
            }
        }
    }

    /// The banner of a skin, playing when somebody is knocked out.
    fn badge_of(&mut self, ui: &Ui, at: egui::Pos2, doc: &Doc, s: &Skin) {
        use crate::menu::badge::play;
        if s.banner.is_empty() || !matches!(self.weapons.moment.as_str(), "down" | "last") {
            return;
        }
        let last = format!("{}-last", s.banner);
        let all = crate::menu::badge::names(&doc.badge_desk.folder);
        let name = if self.weapons.moment == "last" && all.contains(&last) {
            Some(last)
        } else {
            tools::banner_of(doc, &s.banner, 1)
        };
        let Some(b) = name.and_then(|n| play::find(ui.ctx(), &doc.root, &n)) else {
            return;
        };
        let scale = 120.0 / (play::FIELD * 2.0);
        match play::pictures(ui.ctx(), &b, scale * ui.pixels_per_point(), false) {
            Some(pics) => play::draw(
                ui.painter(),
                &b,
                &pics,
                at,
                scale,
                1.0,
                Some(self.weapons.clock),
            ),
            None => ui.ctx().request_repaint(),
        }
    }

    // The timeline

    fn tracks(&self, s: &Skin) -> Vec<Track> {
        let arm = arms::ALL.iter().find(|a| a.name == self.weapons.weapon);
        let mut all = vec![Track::Weapon, Track::Body];
        if arm.is_none_or(|a| !a.blade()) {
            all.push(Track::Magazine);
        }
        all.extend([Track::Action, Track::Left]);
        all.extend((0..s.pieces.len()).map(|i| Track::Piece(i.to_string())));
        if s.pieces.len() > 1 {
            all.push(Track::Piece("all".into()));
        }
        all.extend([Track::Light, Track::Reveal, Track::Cues]);
        all
    }

    fn moment_line(&mut self, ui: &mut Ui, r: Rect, s: &mut Skin, rows: Vec<Track>) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        let p2 = &mut self.weapons;
        // What is played.
        let chips = Rect::from_min_max(
            r.min + vec2(14.0, 10.0),
            pos2(r.right() - 12.0, r.top() + 40.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ScrollArea::horizontal()
                .id_salt("moments")
                .auto_shrink(false)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                        for (n, about) in MOMENTS {
                            let words = match n {
                                "draw" => "Take out",
                                "look" => "Look at",
                                "reload" => "Load",
                                "fire" => "Fire",
                                "fire-2" => "Second",
                                "fire-3" => "Third",
                                "hit" => "Hit",
                                "down" => "Knock-out",
                                _ => "Last one",
                            };
                            let on = p2.moment == n;
                            let before = ui.cursor().left();
                            if super::scene::chip(ui, &c, words, on) {
                                (p2.moment, p2.clock, p2.playing, p2.chosen) =
                                    (n.into(), 0.0, true, None);
                            }
                            let q = Rect::from_min_max(
                                pos2(before, chips.top()),
                                pos2(ui.cursor().left(), chips.bottom()),
                            );
                            if s.moments.contains_key(n) {
                                ui.painter().circle_filled(
                                    q.right_top() + vec2(-9.0, 4.0),
                                    3.0,
                                    ORANGE,
                                );
                            }
                            if ui.rect_contains_pointer(q) {
                                egui::Tooltip::always_open(
                                    ui.ctx().clone(),
                                    ui.layer_id(),
                                    ui.scope_id().with(("moment", n)),
                                    q,
                                )
                                .show(|ui| w::tip(ui, &c, about));
                            }
                        }
                    })
                });
        });
        let y = r.top() + 62.0;
        let (words, path) = if p2.playing {
            ("Pause", icon::PAUSE)
        } else {
            ("Play", icon::PLAY)
        };
        if look::round_button(
            ui,
            &c,
            words,
            pos2(r.left() + 32.0, y),
            34.0,
            path,
            Some(ORANGE),
        )
        .on_hover_ui(|ui| w::tip(ui, &c, &format!("{words}   Space")))
        .clicked()
        {
            p2.playing = !p2.playing;
            if p2.playing && p2.clock >= skin::length(s, &p2.moment) {
                p2.clock = 0.0;
            }
        }
        if w::tool(
            ui,
            &c,
            pos2(r.left() + 74.0, y),
            "From the start",
            "",
            icon::AGAIN,
            false,
        ) {
            (p2.clock, p2.playing) = (0.0, true);
        }
        if w::tool(
            ui,
            &c,
            pos2(r.left() + 112.0, y),
            "Again and again",
            "",
            icon::LOOP,
            p2.again,
        ) {
            p2.again = !p2.again;
        }
        let bar = Rect::from_min_max(
            pos2(r.left() + 138.0, y - 15.0),
            pos2(r.right() - 14.0, y + 15.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                let speeds = [
                    (0.1, "Tenth speed"),
                    (0.25, "Quarter speed"),
                    (0.5, "Half speed"),
                    (1.0, "Full speed"),
                ];
                let a = w::pick(
                    ui,
                    &c,
                    speeds
                        .iter()
                        .find(|s| s.0 == p2.speed)
                        .map_or("Full speed", |s| s.1),
                    None,
                );
                w::menu(&c, &a, 160.0, |ui| {
                    for (v, name) in speeds {
                        if w::entry(ui, &c, name, "", v == p2.speed) {
                            p2.speed = v;
                        }
                    }
                });
                let a = w::pick(ui, &c, &spoken(&p2.weapon), None);
                w::menu(&c, &a, 190.0, |ui| {
                    ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        for one in arms::ALL.iter().filter(|a| a.can_be_held()) {
                            if w::entry(ui, &c, &spoken(one.name), one.about, one.name == p2.weapon)
                            {
                                p2.weapon = one.name.into();
                            }
                        }
                    });
                });
                look::text(
                    ui.painter(),
                    pos2(ui.cursor().left() + 6.0, bar.center().y),
                    Align2::LEFT_CENTER,
                    &format!("{:.2} s", p2.clock),
                    14.0,
                    600.0,
                    c.ink,
                );
            });
        });

        let long = skin::length(s, &p2.moment);
        if p2.pull.is_none() {
            p2.span = (long * 1.05).max(0.2);
        }
        let span = p2.span;
        let names = (r.width() * 0.26).clamp(96.0, 150.0);
        let track = Rect::from_min_max(
            pos2(r.left() + 14.0 + names, r.top() + 86.0),
            pos2(r.right() - 24.0, r.bottom() - 10.0),
        );
        let x = |t: f32| track.left() + t / span * track.width();
        let when = |m: f32| ((m - track.left()) / track.width() * span * 100.0).round() / 100.0;
        // Seconds, which are also the handle for the moment.
        let ruler = Rect::from_min_size(track.min, vec2(track.width(), 18.0));
        let a = ui.interact(
            ruler.expand2(vec2(6.0, 2.0)),
            ui.scope_id().with("time"),
            Sense::click_and_drag(),
        );
        if a.is_pointer_button_down_on()
            && let Some(m) = a.interact_pointer_pos()
        {
            (p2.clock, p2.playing, p2.pull) = (when(m.x).clamp(0.0, long), false, Some(Pull::Head));
        } else if p2.pull == Some(Pull::Head) {
            p2.pull = None;
        }
        if a.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let step = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0]
            .into_iter()
            .find(|s| s / span * track.width() > 46.0)
            .unwrap_or(10.0);
        for i in 0..=(span / step) as usize {
            let t = i as f32 * step;
            look::text(
                &p,
                pos2(x(t) + 4.0, ruler.center().y),
                Align2::LEFT_CENTER,
                &format!("{} s", w::plain(t, 2)),
                11.5,
                450.0,
                c.muted,
            );
            p.vline(
                x(t),
                egui::Rangef::new(ruler.top() + 3.0, track.bottom()),
                Stroke::new(1.0, c.dots.gamma_multiply(0.3)),
            );
        }
        // The end, to pull longer or shorter. Everything in it is stretched along.
        let end = Rect::from_center_size(pos2(x(long), ruler.center().y), vec2(12.0, 20.0));
        let a = ui.interact(end, ui.scope_id().with("end"), Sense::drag());
        if a.drag_started() {
            p2.pull = Some(Pull::End);
        }
        if a.dragged()
            && let Some(m) = a.interact_pointer_pos()
        {
            let to = when(m.x).clamp(0.1, 15.0);
            stretch(
                s.moments
                    .entry(p2.moment.clone())
                    .or_insert_with(|| Moment {
                        seconds: long,
                        ..Default::default()
                    }),
                to,
            );
            p2.playing = false;
            p2.clock = p2.clock.min(to);
        }
        if a.drag_stopped() {
            p2.pull = None;
        }
        if a.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        p.rect_filled(
            Rect::from_center_size(end.center(), vec2(4.0, 16.0)),
            round(2.0),
            c.ink.gamma_multiply(0.5),
        );
        a.on_hover_ui(|ui| {
            w::tip(
                ui,
                &c,
                "How long it takes. What happens in it is stretched along",
            )
        });

        let place = Rect::from_min_max(
            pos2(r.left() + 8.0, ruler.bottom() + 4.0),
            pos2(r.right() - 6.0, r.bottom() - 8.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical()
                .id_salt("tracks")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(place.width() - 8.0, ROW * rows.len() as f32),
                        Sense::hover(),
                    );
                    let p = ui.painter().clone();
                    for (i, t) in rows.iter().enumerate() {
                        let q = Rect::from_min_size(
                            whole.min + vec2(0.0, i as f32 * ROW),
                            vec2(whole.width(), ROW - 2.0),
                        );
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let times = s
                            .moments
                            .get(&p2.moment)
                            .map(|m| t.times(m))
                            .unwrap_or_default();
                        let on = p2.chosen.as_ref().is_some_and(|k| k.0 == *t);
                        let name = Rect::from_min_max(q.min, pos2(track.left() - 30.0, q.bottom()));
                        p.rect_filled(
                            Rect::from_min_max(
                                pos2(track.left(), q.top() + 2.0),
                                pos2(x(long), q.bottom() - 2.0),
                            ),
                            round(7.0),
                            t.tone()
                                .gamma_multiply(if times.is_empty() { 0.06 } else { 0.16 }),
                        );
                        look::short(
                            &p,
                            pos2(q.left() + 8.0, q.center().y),
                            &t.name(s),
                            13.0,
                            if on { 650.0 } else { 480.0 },
                            if times.is_empty() && !on {
                                c.muted
                            } else {
                                c.ink
                            },
                            name.width() - 10.0,
                        );
                        ui.interact(name, ui.scope_id().with(("track", i)), Sense::hover())
                            .on_hover_ui(|ui| w::tip(ui, &c, t.about()));
                        let add = look::tap(
                            ui,
                            &format!("Add to {}", t.name(s)),
                            Rect::from_center_size(
                                pos2(track.left() - 16.0, q.center().y),
                                Vec2::splat(20.0),
                            ),
                        );
                        look::icon(
                            &p,
                            icon::PLUS,
                            add.rect.center(),
                            12.0,
                            2.2,
                            c.ink.gamma_multiply(0.35 + 0.65 * look::lit(ui, &add)),
                        );
                        if add.clicked() {
                            let m = s
                                .moments
                                .entry(p2.moment.clone())
                                .or_insert_with(|| Moment {
                                    seconds: long,
                                    ..Default::default()
                                });
                            p2.chosen =
                                add_key(m, t, p2.clock.min(m.seconds)).map(|k| (t.clone(), k));
                            p2.playing = false;
                        }
                        add.on_hover_ui(|ui| {
                            w::tip(ui, &c, "Add something at the moment that is shown")
                        });
                        for (k, at) in times.iter().enumerate() {
                            let here = pos2(x(*at), q.center().y);
                            let a = ui.interact(
                                Rect::from_center_size(here, Vec2::splat(18.0)),
                                ui.scope_id().with(("key", i, k)),
                                Sense::click_and_drag(),
                            );
                            a.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    format!("{} at {at} s", t.name(s)),
                                )
                            });
                            let this = p2.chosen.as_ref().is_some_and(|c| c.0 == *t && c.1 == k);
                            let size =
                                13.0 + 3.0 * look::lit(ui, &a) + if this { 3.0 } else { 0.0 };
                            let d = size * 0.5;
                            p.add(egui::Shape::convex_polygon(
                                vec![
                                    here + vec2(0.0, -d),
                                    here + vec2(d, 0.0),
                                    here + vec2(0.0, d),
                                    here + vec2(-d, 0.0),
                                ],
                                if this { ORANGE } else { t.tone() },
                                Stroke::new(1.5, c.panel),
                            ));
                            if a.clicked() || a.drag_started() {
                                (p2.chosen, p2.playing) = (Some((t.clone(), k)), false);
                                p2.clock = *at;
                            }
                            if a.drag_started() {
                                p2.pull = Some(Pull::Key(t.clone(), k));
                            }
                            if a.dragged()
                                && p2.pull == Some(Pull::Key(t.clone(), k))
                                && let (Some(m), Some(pos)) =
                                    (s.moments.get_mut(&p2.moment), a.interact_pointer_pos())
                            {
                                let low = if k > 0 { times[k - 1] + 0.01 } else { 0.0 };
                                let high = times.get(k + 1).map_or(m.seconds, |t| t - 0.01);
                                // Cues may change places with others, as they are sorted by time.
                                let to = if *t == Track::Cues {
                                    when(pos.x).clamp(0.0, m.seconds)
                                } else {
                                    when(pos.x).clamp(low.min(high), high)
                                };
                                set_time(m, t, k, to);
                                p2.clock = to;
                            }
                            if a.drag_stopped() {
                                p2.pull = None;
                                if let (Track::Cues, Some(m)) = (t, s.moments.get_mut(&p2.moment)) {
                                    let was = m.cues.get(k).cloned();
                                    m.cues.sort_by(|a, b| a.at.total_cmp(&b.at));
                                    p2.chosen = m
                                        .cues
                                        .iter()
                                        .position(|c| Some(c) == was.as_ref())
                                        .map(|k| (Track::Cues, k));
                                }
                            }
                            if a.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                            }
                        }
                    }
                });
        });
        let at = x(p2.clock.min(span));
        let p = ui.painter();
        p.vline(
            at,
            egui::Rangef::new(ruler.top() + 10.0, r.bottom() - 10.0),
            Stroke::new(2.0, ORANGE),
        );
        p.circle_filled(pos2(at, ruler.top() + 9.0), 5.5, ORANGE);
    }

    fn drop_key(&mut self, s: &mut Skin) -> bool {
        let Some((t, k)) = self.weapons.chosen.take() else {
            return false;
        };
        let Some(m) = s.moments.get_mut(&self.weapons.moment) else {
            return false;
        };
        if k >= t.times(m).len() {
            return false;
        }
        if let Some(l) = t.keys(m) {
            l.remove(k);
        } else if let Some(l) = t.line(m) {
            l.remove(k);
        } else {
            m.cues.remove(k);
        }
        m.pieces.retain(|_, k| !k.is_empty());
        true
    }

    /// What is chosen on the timeline, and the moment around it.
    fn key_settings(&mut self, ui: &mut Ui, doc: &Doc, s: &mut Skin) {
        let c = self.colours;
        let now = self.weapons.moment.clone();
        if let Some((t, k)) = self.weapons.chosen.clone() {
            let fits = s.moments.get(&now).is_some_and(|m| k < t.times(m).len());
            if !fits {
                self.weapons.chosen = None;
            } else {
                let name = t.name(s);
                let mut drop = false;
                w::section(ui, &c, &name, DIAMOND, true, |ui| {
                    let Some(m) = s.moments.get_mut(&now) else {
                        return;
                    };
                    w::about(ui, &c, t.about());
                    if let Some(key) = t.keys(m).and_then(|l| l.get_mut(k)) {
                        w::about(ui, &c, &format!("At {} s", w::plain(key.at, 2)));
                        let part = matches!(t, Track::Piece(_));
                        w::triple(
                            ui,
                            &c,
                            if part {
                                "Move, in cm: to the side, outwards, ahead"
                            } else {
                                "Move, in cm: right, up, ahead"
                            },
                            &mut key.shift,
                            0.1,
                            -60.0,
                        );
                        w::triple(
                            ui,
                            &c,
                            if part {
                                "Turn, in degrees. Y goes around the way it points"
                            } else {
                                "Turn, in degrees: up, left, tilted"
                            },
                            &mut key.turn,
                            1.0,
                            -20000.0,
                        );
                        if matches!(t, Track::Piece(_) | Track::Magazine) {
                            let mut size = key.size.unwrap_or(1.0);
                            if w::slider_to(
                                ui,
                                &c,
                                "Size",
                                "0 makes it vanish",
                                &mut size,
                                (0.0, 3.0),
                                (0.0, 5.0),
                                "",
                                Some(1.0),
                            ) {
                                key.size = Some(size).filter(|v| *v != 1.0);
                            }
                        }
                    } else if let Some(one) = t.line(m).and_then(|l| l.get_mut(k)) {
                        let high = if t == Track::Reveal { 1.0 } else { 4.0 };
                        w::slider(
                            ui,
                            &c,
                            if t == Track::Reveal {
                                "Has appeared"
                            } else {
                                "Brighter by"
                            },
                            "",
                            &mut one[1],
                            (0.0, high),
                            "",
                            None,
                        );
                    } else if let Some(cue) = m.cues.get_mut(k) {
                        cue_settings(ui, &c, doc, cue, &mut self.weapons.heard);
                    }
                    if w::wide(ui, &c, "Take this away", Some(icon::TRASH), Kind::Plain) {
                        drop = true;
                    }
                });
                if drop {
                    self.drop_key(s);
                }
            }
        }
        w::section(ui, &c, "This moment", icon::SPEED, true, |ui| {
            if let Some(m) = s.moments.get_mut(&now) {
                let mut long = m.seconds;
                if w::slider_to(
                    ui,
                    &c,
                    "Length",
                    "What happens in it is stretched along",
                    &mut long,
                    (0.1, 6.0),
                    (0.1, 15.0),
                    " s",
                    None,
                ) {
                    stretch(m, long);
                }
                w::slider_to(
                    ui,
                    &c,
                    "One after another",
                    "Seconds that each copy of an added part begins after the one before",
                    &mut m.stagger,
                    (0.0, 0.3),
                    (0.0, 2.0),
                    " s",
                    Some(0.0),
                );
                if w::wide(ui, &c, "As it usually is", Some(icon::TRASH), Kind::Plain) {
                    s.moments.remove(&now);
                    self.weapons.chosen = None;
                }
            } else {
                w::about(
                    ui,
                    &c,
                    "This skin does nothing of its own here. Add something in the timeline, or start from what another skin does:",
                );
                let all: Vec<(String, String)> = doc
                    .skins
                    .names()
                    .into_iter()
                    .filter(|n| {
                        doc.skins
                            .get(n)
                            .is_some_and(|o| o.moments.contains_key(&now))
                    })
                    .map(|n| (n, String::new()))
                    .collect();
                if let Some(i) = w::list(
                    ui,
                    &c,
                    "Take it from",
                    "Its movement, light and effects",
                    "Choose a skin",
                    &all,
                ) && let Some(m) = doc
                    .skins
                    .get(&all[i].0)
                    .and_then(|o| o.moments.get(&now).cloned())
                {
                    let mut m = m;
                    m.pieces.retain(|k, _| {
                        k == "all" || k.parse::<usize>().is_ok_and(|k| k < s.pieces.len())
                    });
                    s.moments.insert(now.clone(), m);
                }
            }
        });
        let charms: Vec<(String, String)> = std::iter::once(("None".to_string(), String::new()))
            .chain(doc.charms.names().into_iter().map(|n| (n, String::new())))
            .collect();
        w::section(ui, &c, "On the stage", icon::EYE, false, |ui| {
            if let Some(i) = w::list(
                ui,
                &c,
                "Charm",
                "What hangs on it here. It doesn't belong to the skin",
                if self.weapons.hangs.is_empty() {
                    "None"
                } else {
                    &self.weapons.hangs
                },
                &charms,
            ) {
                self.weapons.hangs = if i == 0 {
                    String::new()
                } else {
                    charms[i].0.clone()
                };
            }
            w::slider(
                ui,
                &c,
                "Closer",
                "",
                &mut self.weapons.near,
                (0.7, 5.0),
                "",
                Some(0.85),
            );
        });
    }

    // Charms

    fn charms_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        right: Rect,
        doc: &mut Doc,
        busy: bool,
        _: &mut [Action],
    ) {
        let c = self.colours;
        self.weapons.shown = None;
        if doc.charms.get(&self.weapons.charm).is_none() {
            self.open_gear("little-ghost");
        }
        let name = self.weapons.charm.clone();
        if !busy {
            self.stage.hands = None;
            let done = doc.charms.commit(&name).and_then(|()| doc.gear_changed());
            let before = self.stage.model().to_string();
            let model = charm::model_name(&name);
            if let Err(e) = done.and_then(|()| self.stage.show(doc, &model, c.dark)) {
                self.weapons.wrong = Some(e);
            }
            if before != model {
                self.stage.aim(super::stage::WHOLE);
                self.stage.face_front();
                self.stage.jump();
            }
        }
        self.turntable(ui, body);
        let Some(old) = doc.charms.get(&name) else {
            return;
        };
        let mut s: Charm = (*old).clone();
        w::float(ui, &c, right, 24.0);
        w::column(
            ui,
            "charm settings",
            right.shrink2(vec2(12.0, 10.0)),
            |ui| {
                ui.push_id(name.clone(), |ui| {
                    about_field(ui, &c, &mut s.about);
                    w::slider_to(
                        ui,
                        &c,
                        "Cord",
                        "How long it is, in centimetres",
                        &mut s.cord,
                        (0.2, 5.0),
                        (0.1, 10.0),
                        " cm",
                        None,
                    );
                    paints(ui, &c, &mut s.paints);
                    layers(ui, &c, &mut s.layers);
                    w::section(ui, &c, "Its parts", icon::CUBE, true, |ui| {
                        w::about(
                            ui,
                            &c,
                            "Each in centimetres from the end of the cord, so below is less than 0",
                        )
                    });
                    let (mut gone, mut twice) = (None, None);
                    for (i, one) in s.solids.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            w::section(
                                ui,
                                &c,
                                &format!("{} {}", i + 1, spoken(&one.shape)),
                                icon::CUBE,
                                false,
                                |ui| {
                                    named(ui, &c, "Shape", &SHAPES, &mut one.shape);
                                    named(ui, &c, "Colour", &PAINTS, &mut one.paint);
                                    w::triple(
                                        ui,
                                        &c,
                                        "Middle: right, up, to the front",
                                        &mut one.at,
                                        0.02,
                                        -20.0,
                                    );
                                    w::triple(
                                        ui,
                                        &c,
                                        "Size: wide, high, deep",
                                        &mut one.size,
                                        0.02,
                                        0.05,
                                    );
                                    w::triple(
                                        ui,
                                        &c,
                                        "Turn in degrees",
                                        &mut one.turn,
                                        1.0,
                                        -360.0,
                                    );
                                    w::switch(
                                        ui,
                                        &c,
                                        "On both sides",
                                        "Once more on the other side, as for eyes and ears",
                                        &mut one.mirror,
                                    );
                                    if w::wide(ui, &c, "Duplicate", Some(icon::COPY), Kind::Plain) {
                                        twice = Some(i);
                                    }
                                    if w::wide(
                                        ui,
                                        &c,
                                        "Take it away",
                                        Some(icon::TRASH),
                                        Kind::Plain,
                                    ) {
                                        gone = Some(i);
                                    }
                                },
                            )
                        });
                    }
                    if let Some(i) = twice.filter(|_| s.solids.len() < charm::MAX_SOLIDS) {
                        s.solids.insert(i + 1, s.solids[i].clone());
                    }
                    if let Some(i) = gone.filter(|_| s.solids.len() > 1) {
                        s.solids.remove(i);
                    }
                    if s.solids.len() < charm::MAX_SOLIDS
                        && w::wide(ui, &c, "Add a part", Some(icon::PLUS), Kind::Main)
                    {
                        s.solids.push(Solid {
                            at: [0.0, -1.5, 0.0],
                            ..Default::default()
                        });
                    }
                });
            },
        );
        if s != *old {
            match s.check() {
                Ok(()) => doc.charms.edit(&name, s),
                Err(e) => self.weapons.wrong = Some(e),
            }
        }
    }

    // Voices

    fn voices_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        (left, right): (Rect, Rect),
        doc: &mut Doc,
        busy: bool,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        self.weapons.shown = None;
        if doc.voices.get(&self.weapons.voice).is_none() {
            self.open_gear("pocket-robot");
        }
        let name = self.weapons.voice.clone();
        if !busy && let Err(e) = doc.voices.commit(&name) {
            self.weapons.wrong = Some(e);
        }
        let Some(old) = doc.voices.get(&name) else {
            return;
        };
        let mut v: Voice = (*old).clone();
        // Lines need no picture behind them.
        ui.painter().rect_filled(body, round(30.0), c.fill);
        let middle = Rect::from_min_max(
            pos2(left.right() + 14.0, left.top()),
            pos2(right.left() - 14.0, left.bottom()),
        );
        let sounds = sounds(doc);
        w::float(ui, &c, middle, 24.0);
        w::column(ui, "voice lines", middle.shrink2(vec2(14.0, 12.0)), |ui| {
            ui.push_id(name.clone(), |ui| {
                let mut all: Vec<(String, String)> = USUAL.iter().map(|u| (u.0.to_string(), u.1.to_string())).collect();
                all.extend(v.lines.keys().filter(|k| !USUAL.iter().any(|u| u.0 == **k)).map(|k| (k.clone(), "A moment that a script of this game asks for".into())));
                for (moment, about) in all {
                    let count = v.lines.get(&moment).map_or(0, Vec::len);
                    w::section(ui, &c, &format!("{}    {count}", spoken(&moment)), icon::SMILE, count > 0, |ui| {
                        let mut words = about.chars();
                        w::about(ui, &c, &words.next().map_or(String::new(), |f| f.to_uppercase().chain(words).collect()));
                        let lines = v.lines.entry(moment.clone()).or_default();
                        let mut gone = None;
                        for (i, l) in lines.iter_mut().enumerate() {
                            ui.push_id((&moment, i), |ui| {
                                w::text(ui, &c, "Words", "Shown at the bottom of the screen", &mut l.words, "Nothing is shown", "");
                                if let Some(k) = w::list(ui, &c, "Sound", "A recording in the folder sounds, or a piece from the page Music", if l.sound.is_empty() { "None" } else { &l.sound }, &sounds) {
                                    l.sound = if k == 0 { String::new() } else { sounds[k].0.clone() };
                                }
                                w::slider(ui, &c, "How often", "Compared with the other lines of this moment", &mut l.often, (0.05, 2.0), "", Some(1.0));
                                ui.horizontal(|ui| {
                                    if !l.sound.is_empty() && w::small(ui, &c, "Listen", "").clicked() {
                                        actions.push(Action::Hear(l.sound.clone(), l.volume * v.volume));
                                    }
                                    if w::small(ui, &c, "Take away", "").clicked() {
                                        gone = Some(i);
                                    }
                                });
                                w::gap_line(ui, &c);
                            });
                        }
                        if let Some(i) = gone {
                            lines.remove(i);
                        }
                        if w::wide(ui, &c, "Add a line", Some(icon::PLUS), Kind::Plain) {
                            lines.push(Line { words: "...".into(), ..Default::default() });
                        }
                    });
                }
            });
        });
        v.lines.retain(|_, l| !l.is_empty());
        w::float(ui, &c, right, 24.0);
        w::column(
            ui,
            "voice settings",
            right.shrink2(vec2(12.0, 10.0)),
            |ui| {
                ui.push_id(name.clone(), |ui| {
                about_field(ui, &c, &mut v.about);
                w::text(ui, &c, "Name", "Shown with the words", &mut v.who, "Nobody", "");
                w::slider(ui, &c, "Loudness", "", &mut v.volume, (0.0, 2.0), "", Some(1.0));
                w::slider_to(ui, &c, "Pitch", "Below 1 is deeper and slower", &mut v.pitch, (0.5, 2.0), (0.25, 4.0), "", Some(1.0));
                w::slider_to(ui, &c, "Keeps quiet for", "Seconds before this voice speaks again", &mut v.gap, (0.0, 20.0), (0.0, 120.0), " s", None);
                w::section(ui, &c, "How likely", icon::DICE, true, |ui| {
                    w::about(ui, &c, "Whether something is said at all when a moment comes");
                    for k in v.lines.keys().cloned().collect::<Vec<_>>() {
                        let mut much = v.chance.get(&k).copied().unwrap_or(1.0);
                        if w::slider(ui, &c, &spoken(&k), "", &mut much, (0.0, 1.0), "", Some(1.0)) {
                            v.chance.insert(k, much);
                        }
                    }
                });
                w::about(ui, &c, "Only use recordings that you made or may use, and never the voice of somebody who hasn't agreed to it.");
            });
            },
        );
        if v != *old {
            match v.check() {
                Ok(()) => doc.voices.edit(&name, v),
                Err(e) => self.weapons.wrong = Some(e),
            }
        }
    }
}

/// The player of the open scene gets it, with a rifle if they carry nothing yet.
fn give(doc: &mut Doc, what: &str, name: &str, weapon: &str) -> Result<(), String> {
    let mut op = arms::again(&doc.scene);
    if op["list"].as_array().is_none_or(|l| l.is_empty()) {
        op["list"] = serde_json::json!([weapon]);
    }
    for w in op["list"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|w| w.as_object_mut())
    {
        w.remove(what);
        if what == "skin" {
            w.remove("finish");
        }
    }
    op[what] = serde_json::json!(name);
    doc.load_for(std::slice::from_ref(&op))?;
    doc.edit(|s, l| arms::change(s, &op, l).map(|_| ()))
}

/// Every time in it goes along.
fn stretch(m: &mut Moment, to: f32) {
    let to = to.clamp(0.05, 15.0);
    let by = to / m.seconds.max(0.01);
    m.seconds = to;
    let fit = |t: &mut f32| *t = (*t * by).min(to);
    for l in [
        &mut m.weapon,
        &mut m.body,
        &mut m.magazine,
        &mut m.action,
        &mut m.left,
    ]
    .into_iter()
    .chain(m.pieces.values_mut())
    {
        l.iter_mut().for_each(|k| fit(&mut k.at));
    }
    m.light
        .iter_mut()
        .chain(&mut m.reveal)
        .for_each(|l| fit(&mut l[0]));
    m.cues.iter_mut().for_each(|c| fit(&mut c.at));
}

fn set_time(m: &mut Moment, t: &Track, k: usize, to: f32) {
    if let Some(l) = t.keys(m) {
        l[k].at = to;
    } else if let Some(l) = t.line(m) {
        l[k][0] = to;
    } else {
        m.cues[k].at = to;
    }
}

/// Something new at this time, which leaves everything as it is until it is changed. Gives back its number.
fn add_key(m: &mut Moment, t: &Track, at: f32) -> Option<usize> {
    let at = (at * 100.0).round() / 100.0;
    if let Some(i) = t.times(m).iter().position(|o| (o - at).abs() < 0.011) {
        if *t != Track::Cues {
            return Some(i);
        }
    }
    let i = t.times(m).iter().filter(|o| **o <= at).count();
    let long = m.seconds;
    if let Some(l) = t.keys(m) {
        if l.is_empty() {
            // It starts and ends where it rests.
            l.push(At::default());
            if at > 0.05 && at < long - 0.05 {
                l.push(At {
                    at,
                    ..Default::default()
                });
            }
            l.push(At {
                at: long,
                ..Default::default()
            });
            return Some(if l.len() == 3 { 1 } else { 0 });
        }
        let (a, b) = (i.checked_sub(1).map(|i| l[i].clone()), l.get(i).cloned());
        let (Some(a), Some(b)) = (a.clone().or(b.clone()), b.or(a)) else {
            return None;
        };
        let u = if b.at > a.at {
            ((at - a.at) / (b.at - a.at)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mix = |p: [f32; 3], q: [f32; 3]| {
            std::array::from_fn(|i| ((p[i] + (q[i] - p[i]) * u) * 100.0).round() / 100.0)
        };
        let size = a.size.unwrap_or(1.0) + (b.size.unwrap_or(1.0) - a.size.unwrap_or(1.0)) * u;
        l.insert(
            i,
            At {
                at,
                shift: mix(a.shift, b.shift),
                turn: mix(a.turn, b.turn),
                size: Some(size).filter(|s| *s != 1.0),
            },
        );
    } else if *t == Track::Cues {
        m.cues.insert(
            i,
            Cue {
                at,
                sound: "reload-in".into(),
                volume: Some(0.6),
                ..Default::default()
            },
        );
    } else if let Some(l) = t.line(m) {
        if l.is_empty() {
            *l = if *t == Track::Reveal {
                vec![[0.0, 0.0], [long, 1.0]]
            } else {
                vec![
                    [0.0, 0.0],
                    [(long * 0.5 * 100.0).round() / 100.0, 2.0],
                    [long, 0.0],
                ]
            };
            return Some(1);
        }
        let (a, b) = (l[i.saturating_sub(1)], l[i.min(l.len() - 1)]);
        let u = if b[0] > a[0] {
            ((at - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
        } else {
            0.0
        };
        l.insert(i, [at, a[1] + (b[1] - a[1]) * u]);
    }
    Some(i)
}

fn swatch(p: &Painter, r: Rect, one: &Card, tab: Tab) {
    let [main, bright, accent] = one.colours.map(w::paint);
    p.rect_filled(r, round(14.0), main);
    let p = p.with_clip_rect(r.shrink(1.0).intersect(p.clip_rect()));
    if tab == Tab::Voices {
        for i in 0..9 {
            let high =
                r.height() * 0.5 * (0.25 + 0.75 * ((i * 7 + one.name.len() * 3) % 9) as f32 / 8.0);
            p.rect_filled(
                Rect::from_center_size(
                    r.center() + vec2((i as f32 - 4.0) * 8.0, 0.0),
                    vec2(4.0, high),
                ),
                round(2.0),
                if i % 3 == 1 { accent } else { bright },
            );
        }
        return;
    }
    // Its own kind of slant for each, so that they are told apart at a glance.
    let seed = one
        .name
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31) ^ b as u32);
    let lean = (seed % 7) as f32 / 7.0 - 0.2;
    for i in 0..3 {
        let x =
            r.left() + r.width() * (0.2 + 0.28 * i as f32 + (seed >> (i * 4) & 15) as f32 * 0.006);
        let (a, b) = (
            pos2(x - r.height() * lean, r.top() - 4.0),
            pos2(x + r.height() * lean, r.bottom() + 4.0),
        );
        p.line_segment([a, b], Stroke::new(9.0, bright.gamma_multiply(0.16)));
        p.line_segment(
            [a, b],
            Stroke::new(1.5 + i as f32, if i == 1 { accent } else { bright }),
        );
    }
    p.circle_filled(r.right_bottom() - vec2(18.0, 16.0), 7.0, accent);
    p.circle_filled(r.right_bottom() - vec2(18.0, 16.0), 3.0, bright);
}

fn about_field(ui: &mut Ui, c: &Palette, v: &mut String) {
    w::label(ui, c, "What it is");
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    w::field(ui, c, r, v, "One sentence about it", None);
}

/// One of a list of names with words about each.
fn named(ui: &mut Ui, c: &Palette, name: &str, all: &[(&str, &str)], v: &mut String) {
    let list: Vec<(String, String)> = all.iter().map(|a| (spoken(a.0), a.1.to_string())).collect();
    if let Some(i) = w::list(ui, c, name, "", &spoken(v), &list) {
        *v = all[i].0.into();
    }
}

fn paints(ui: &mut Ui, c: &Palette, v: &mut std::collections::BTreeMap<String, Paint>) {
    w::section(ui, c, "Colours", icon::LOOK, true, |ui| {
        for (name, about) in PAINTS {
            let mut p = v.get(name).cloned().unwrap_or_default();
            let old = p.clone();
            ui.push_id(name, |ui| {
                w::color(ui, c, &spoken(name), about, &mut p.color);
                if name != "glow" {
                    let word = |m: &Material| {
                        serde_json::to_value(m)
                            .ok()
                            .and_then(|v| v.as_str().map(spoken))
                            .unwrap_or_default()
                    };
                    let all: Vec<(String, String)> = Material::ALL
                        .iter()
                        .map(|m| (word(m), String::new()))
                        .collect();
                    if let Some(i) = w::list(ui, c, "Made of", "", &word(&p.material), &all) {
                        p.material = Material::ALL[i];
                    }
                    let mut rough = p.rough.unwrap_or(0.45);
                    if w::slider(
                        ui,
                        c,
                        "Dull",
                        "0.05 is wet, 0.9 is chalk",
                        &mut rough,
                        (0.02, 1.0),
                        "",
                        None,
                    ) {
                        p.rough = Some(rough);
                    }
                }
            });
            if p != old {
                v.insert(name.into(), p);
            }
        }
    });
}

fn layers(ui: &mut Ui, c: &Palette, v: &mut Vec<Layer>) {
    let (mut gone, mut up) = (None, None);
    for (i, l) in v.iter_mut().enumerate() {
        ui.push_id(("layer", i), |ui| {
            w::section(
                ui,
                c,
                &format!("Pattern: {}", spoken(&l.kind)),
                icon::WIND,
                i == 0,
                |ui| {
                    named(ui, c, "Pattern", &KINDS, &mut l.kind);
                    w::label(ui, c, "Lies on");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                        for (name, _) in PAINTS {
                            let on = l.on.iter().any(|o| o == name);
                            if super::scene::chip(ui, c, &spoken(name), on) {
                                if !on {
                                    l.on.push(name.into());
                                } else if l.on.len() > 1 {
                                    l.on.retain(|o| o != name);
                                }
                            }
                        }
                    });
                    w::color(ui, c, "First colour", "", &mut l.color);
                    w::color(ui, c, "Second colour", "", &mut l.color2);
                    for k in KNOBS {
                        let most = match k.name {
                            "scale" => 6.0,
                            "speed" => 3.0,
                            "glow" => 12.0,
                            _ => k.high,
                        };
                        if let Some(x) = l.knob(k.name) {
                            w::slider_to(
                                ui,
                                c,
                                &spoken(k.name),
                                k.about,
                                x,
                                (k.low.max(-most), most),
                                (k.low, k.high),
                                "",
                                None,
                            );
                        }
                    }
                    w::triple(
                        ui,
                        c,
                        "Drifts: ahead, up, to the right",
                        &mut l.way,
                        0.02,
                        -1.0,
                    );
                    l.way = l.way.map(|x| x.min(1.0));
                    w::slider_to(
                        ui,
                        c,
                        "Wakes with a shot",
                        "How much brighter it gets for a moment",
                        &mut l.wakes,
                        (0.0, 6.0),
                        (0.0, 10.0),
                        "",
                        Some(1.0),
                    );
                    if i > 0
                        && w::wide(ui, c, "Below the one before", Some(icon::DOWN), Kind::Plain)
                    {
                        up = Some(i);
                    }
                    if w::wide(
                        ui,
                        c,
                        "Take this pattern away",
                        Some(icon::TRASH),
                        Kind::Plain,
                    ) {
                        gone = Some(i);
                    }
                },
            )
        });
    }
    if let Some(i) = up {
        v.swap(i, i - 1);
    }
    if let Some(i) = gone {
        v.remove(i);
    }
    if v.len() < MAX_LAYERS && w::wide(ui, c, "Add a pattern", Some(icon::PLUS), Kind::Main) {
        v.push(Layer::default());
    }
}

/// None, then everything that can be heard once.
fn sounds(doc: &Doc) -> Vec<(String, String)> {
    let folder = doc.sounds();
    let mut all = vec![("None".to_string(), String::new())];
    all.extend(
        crate::studio::names(&folder)
            .into_iter()
            .chain(crate::audio::files(&folder).into_iter().map(|f| f.0))
            .map(|n| (n, String::new())),
    );
    all.extend(
        crate::sound::SOUNDS
            .iter()
            .filter(|s| !s.endless)
            .map(|s| (s.name.to_string(), String::new())),
    );
    all
}
fn effects(doc: &Doc, first: &str) -> Vec<(String, String)> {
    std::iter::once((first.to_string(), String::new()))
        .chain(doc.effects.names().into_iter().map(|n| {
            let about = doc
                .effects
                .get(&n)
                .map_or(String::new(), |e| e.about.clone());
            (n, about)
        }))
        .collect()
}

fn cue_settings(
    ui: &mut Ui,
    c: &Palette,
    doc: &Doc,
    cue: &mut Cue,
    heard: &mut Vec<(String, f32)>,
) {
    w::about(ui, c, &format!("At {} s", w::plain(cue.at, 2)));
    let all = effects(doc, "None");
    if let Some(i) = w::list(
        ui,
        c,
        "Effect",
        "From the page Effects",
        if cue.effect.is_empty() {
            "None"
        } else {
            &cue.effect
        },
        &all,
    ) {
        cue.effect = if i == 0 {
            String::new()
        } else {
            all[i].0.clone()
        };
    }
    if !cue.effect.is_empty() {
        let places = [
            ("muzzle", "At the muzzle"),
            ("magazine", "At the magazine"),
            ("sight", "At the sights"),
            ("grip", "At the grip"),
            ("eject", "Where cases fly out"),
            ("there", "Where somebody was hit"),
        ];
        let list: Vec<(String, String)> = places
            .iter()
            .map(|p| (p.1.to_string(), String::new()))
            .collect();
        let now = places
            .iter()
            .find(|p| p.0 == cue.place)
            .map_or("At the muzzle", |p| p.1);
        if let Some(i) = w::list(ui, c, "Where", "", now, &list) {
            cue.place = places[i].0.into();
        }
        let mut size = cue.size.unwrap_or(1.0);
        if w::slider_to(
            ui,
            c,
            "Effect size",
            "At the weapon 0.2 to 0.6 is enough, as it is seen from near",
            &mut size,
            (0.05, 4.0),
            (0.02, 20.0),
            "",
            Some(1.0),
        ) {
            cue.size = Some(size);
        }
    }
    let all = sounds(doc);
    if let Some(i) = w::list(
        ui,
        c,
        "Sound",
        "From the page Music or the folder sounds",
        if cue.sound.is_empty() {
            "None"
        } else {
            &cue.sound
        },
        &all,
    ) {
        cue.sound = if i == 0 {
            String::new()
        } else {
            all[i].0.clone()
        };
    }
    if !cue.sound.is_empty() {
        let (mut volume, mut pitch) = (cue.volume.unwrap_or(1.0), cue.pitch.unwrap_or(1.0));
        if w::slider(
            ui,
            c,
            "Loudness",
            "",
            &mut volume,
            (0.0, 2.0),
            "",
            Some(1.0),
        ) {
            cue.volume = Some(volume);
        }
        if w::slider_to(
            ui,
            c,
            "Pitch",
            "Below 1 is deeper",
            &mut pitch,
            (0.5, 2.0),
            (0.25, 4.0),
            "",
            Some(1.0),
        ) {
            cue.pitch = Some(pitch);
        }
        if w::wide(ui, c, "Listen", Some(icon::PLAY), Kind::Plain) {
            heard.push((cue.sound.clone(), volume));
        }
    }
}

fn skin_settings(ui: &mut Ui, c: &Palette, doc: &Doc, s: &mut Skin, _: &mut [Action]) {
    about_field(ui, c, &mut s.about);
    paints(ui, c, &mut s.paints);
    layers(ui, c, &mut s.layers);
    shape::settings(ui, c, s);
    let (mut gone, mut twice) = (None, None);
    for (i, p) in s.pieces.iter_mut().enumerate() {
        ui.push_id(("piece", i), |ui| {
            w::section(
                ui,
                c,
                &format!("Part {i}: {}", spoken(&p.shape)),
                icon::GEM,
                false,
                |ui| {
                    piece_settings(ui, c, p);
                    if w::wide(ui, c, "Duplicate", Some(icon::COPY), Kind::Plain) {
                        twice = Some(i);
                    }
                    if w::wide(ui, c, "Take this part away", Some(icon::TRASH), Kind::Plain) {
                        gone = Some(i);
                    }
                },
            )
        });
    }
    if let Some(i) = twice {
        s.pieces.push(s.pieces[i].clone());
    }
    if let Some(i) = gone {
        s.pieces.remove(i);
        // Those after it move up by one.
        for m in s.moments.values_mut() {
            m.pieces = std::mem::take(&mut m.pieces)
                .into_iter()
                .filter_map(|(k, v)| match k.parse::<usize>() {
                    Ok(n) if n == i => None,
                    Ok(n) if n > i => Some(((n - 1).to_string(), v)),
                    _ => Some((k, v)),
                })
                .collect();
        }
    }
    if w::wide(ui, c, "Add a part", Some(icon::PLUS), Kind::Main) {
        s.pieces.push(Piece::default());
    }
    w::section(ui, c, "Shots and knock-outs", BULLET, true, |ui| {
        for (key, name, usual) in [
            ("muzzle", "At the muzzle", "muzzle-flash"),
            ("tracer", "Line of a shot", "bullet-tracer"),
            ("impact", "Where it lands", "bullet-impact"),
        ] {
            let all = effects(doc, "As usual");
            if let Some(i) = w::list(
                ui,
                c,
                name,
                &format!("An effect from the page Effects. Usually {usual}"),
                s.effects.get(key).map_or("As usual", |v| v),
                &all,
            ) {
                if i == 0 {
                    s.effects.remove(key);
                } else {
                    s.effects.insert(key.into(), all[i].0.clone());
                }
            }
        }
        let all = sounds(doc);
        if let Some(i) = w::list(
            ui,
            c,
            "Sound of a shot",
            "",
            if s.shot.is_empty() {
                "As usual"
            } else {
                &s.shot
            },
            &all,
        ) {
            s.shot = if i == 0 {
                String::new()
            } else {
                all[i].0.clone()
            };
        }
        // Families of badges, by the one for the first knock-out, and then all single ones.
        let names = crate::menu::badge::names(&doc.badge_desk.folder);
        let mut all = vec![("None".to_string(), String::new())];
        all.extend(names.iter().filter_map(|n| n.strip_suffix("-1")).map(|n| {
            (
                n.to_string(),
                "Grows with every knock-out in a row".to_string(),
            )
        }));
        let member = |n: &str| {
            all.iter().any(|a| {
                n.strip_prefix(a.0.as_str())
                    .is_some_and(|r| r.starts_with('-'))
            })
        };
        let single: Vec<(String, String)> = names
            .iter()
            .filter(|n| !member(n))
            .map(|n| (n.clone(), "The same one every time".to_string()))
            .collect();
        all.extend(single);
        if let Some(i) = w::list(
            ui,
            c,
            "Banner",
            "Shown when the player knocks somebody out. Made on the page Menus, under Badges",
            if s.banner.is_empty() {
                "None"
            } else {
                &s.banner
            },
            &all,
        ) {
            s.banner = if i == 0 {
                String::new()
            } else {
                all[i].0.clone()
            };
        }
    });
}

fn piece_settings(ui: &mut Ui, c: &Palette, p: &mut Piece) {
    named(ui, c, "Shape", &SHAPES, &mut p.shape);
    named(ui, c, "Colour", &PAINTS, &mut p.paint);
    named(ui, c, "Where", &SPOTS, &mut p.on);
    if !matches!(p.on.as_str(), "muzzle" | "back") {
        w::slider_to(
            ui,
            c,
            "Along the weapon",
            "0 is at the grip and 1 at the muzzle",
            &mut p.along,
            (-0.3, 1.1),
            (-1.0, 2.0),
            "",
            None,
        );
    }
    w::slider_to(
        ui,
        c,
        "Away from it",
        "",
        &mut p.lift,
        (-2.0, 8.0),
        (-20.0, 40.0),
        " cm",
        Some(0.0),
    );
    w::triple(
        ui,
        c,
        "Size in cm: along, high, thick",
        &mut p.size,
        0.05,
        0.05,
    );
    p.size = p.size.map(|v| v.min(40.0));
    w::slider_to(
        ui,
        c,
        "Leans back",
        "Towards the player",
        &mut p.lean,
        (-90.0, 90.0),
        (-180.0, 180.0),
        "°",
        Some(0.0),
    );
    w::slider_to(
        ui,
        c,
        "Turned",
        "Around the way it points",
        &mut p.turn,
        (-180.0, 180.0),
        (-360.0, 360.0),
        "°",
        Some(0.0),
    );
    let mut copies = p.copies as f32;
    if w::slider(ui, c, "Copies", "", &mut copies, (1.0, 12.0), "", Some(1.0)) {
        p.copies = copies.round() as u32;
    }
    if p.copies > 1 {
        w::slider_to(
            ui,
            c,
            "Apart",
            "From one to the next. Around the barrel it is how far they are from its middle",
            &mut p.gap,
            (0.0, 8.0),
            (-40.0, 40.0),
            " cm",
            None,
        );
        w::slider(
            ui,
            c,
            "Each smaller by",
            "",
            &mut p.shrink,
            (0.0, 0.5),
            "",
            Some(0.0),
        );
    }
    w::slider_to(
        ui,
        c,
        "Spins",
        "All the time",
        &mut p.spin,
        (-360.0, 360.0),
        (-2000.0, 2000.0),
        "°/s",
        Some(0.0),
    );
    w::slider_to(
        ui,
        c,
        "Floats",
        "Up and down by so much",
        &mut p.hover,
        (0.0, 1.0),
        (0.0, 20.0),
        " cm",
        Some(0.0),
    );
    w::slider_to(
        ui,
        c,
        "Jumps with a shot",
        "",
        &mut p.kick,
        (0.0, 3.0),
        (-20.0, 20.0),
        " cm",
        Some(0.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_changes_nothing_by_itself() {
        let mut m = Moment {
            seconds: 2.0,
            ..Default::default()
        };
        assert_eq!(add_key(&mut m, &Track::Weapon, 1.0), Some(1));
        m.weapon[1].shift = [4.0, 0.0, 0.0];
        assert_eq!(add_key(&mut m, &Track::Weapon, 0.5), Some(1));
        assert_eq!((m.weapon.len(), m.weapon[1].shift), (4, [2.0, 0.0, 0.0]));
        assert_eq!(
            add_key(&mut m, &Track::Weapon, 0.5),
            Some(1),
            "one that is there is only chosen"
        );
        assert_eq!(add_key(&mut m, &Track::Light, 1.0), Some(1));
        assert_eq!(add_key(&mut m, &Track::Cues, 0.3), Some(0));
        stretch(&mut m, 4.0);
        assert_eq!(
            (m.weapon[2].at, m.light[1][0], m.cues[0].at),
            (2.0, 2.0, 0.6)
        );
        let s = Skin {
            moments: [("look".to_string(), m)].into(),
            ..Default::default()
        };
        s.check().unwrap();
    }
}

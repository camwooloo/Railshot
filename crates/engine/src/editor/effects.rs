//! The page for visual effects: all of them as small moving pictures, the chosen one large, its layers over time below
//! it, and every setting of a layer at the right.

use super::curves::{cells, colours, curve, ribbon};
use super::stage::Back;
use super::widgets::{self as w, Kind, ORANGE, Palette, icon, look, round, spoken};
use super::{Action, Editor, Facts};
use crate::doc::Doc;
use crate::scene::{Object, Shape};
use crate::vfx::{
    Chosen, Effect, Flash, Knob, Layer, MAX_LAYERS, mini, pictures, ready, tools::on_stage,
};
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, Rect, ScrollArea, Sense, Shape as Form,
    Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use glam::Vec3;
use railshot_front::home::Desk;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Page {
    name: String,
    /// The layer whose settings are shown, or the effect as a whole.
    layer: Option<String>,
    group: Option<&'static str>,
    own: bool,
    find: String,
    /// How old the effect on the stage is.
    clock: f32,
    playing: bool,
    again: bool,
    speed: f32,
    back: Back,
    /// It flies around, or it doesn't, or as the effect itself says.
    flies: Option<bool>,
    /// Only the chosen layer is shown.
    alone: bool,
    rename: Option<String>,
    /// What is being pulled on the timeline, its value before and where the mouse was.
    pull: Option<(Grip, f32, f32)>,
    /// The seconds from the left to the right of the timeline.
    span: f32,
    /// What stands on the stage: made from the first one, for this layer alone.
    shown: Option<(Arc<Effect>, Option<String>, Arc<Effect>)>,
    sheet: Option<TextureHandle>,
    asked: bool,
    frames: HashMap<String, (Arc<Effect>, (f32, f32))>,
    /// Layers to add, each as an effect of its own.
    parts: Vec<(&'static str, Arc<Effect>, (f32, f32))>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Head,
    Length,
    Start(usize),
    Lasts(usize),
    Life(usize),
}

impl Default for Page {
    fn default() -> Self {
        Self {
            name: "campfire".into(),
            layer: None,
            group: None,
            own: false,
            find: String::new(),
            clock: 0.0,
            playing: true,
            again: true,
            speed: 1.0,
            back: Back::Studio,
            flies: None,
            alone: false,
            rename: None,
            pull: None,
            span: 2.0,
            shown: None,
            sheet: None,
            asked: false,
            frames: HashMap::new(),
            parts: vec![],
        }
    }
}

impl Page {
    pub fn name(&self) -> String {
        self.name.clone()
    }
}

const GROUPS: [(&str, &[&str]); 6] = [
    (
        "Fire",
        &[
            "campfire",
            "torch",
            "candle",
            "embers",
            "explosion",
            "small-blast",
            "fireworks",
        ],
    ),
    (
        "Magic",
        &[
            "magic-circle",
            "healing",
            "portal",
            "level-up",
            "teleport",
            "black-hole",
            "magic-missile-trail",
            "beam",
            "ice-burst",
        ],
    ),
    (
        "Hits",
        &[
            "hit-sparks",
            "sword-slash",
            "shockwave",
            "landing-dust",
            "explosion",
            "small-blast",
            "lightning-strike",
            "electric-arc",
        ],
    ),
    (
        "Nature",
        &[
            "fireflies",
            "falling-leaves",
            "blossoms",
            "snow-flurry",
            "dust-wind",
            "embers",
            "lightning-strike",
        ],
    ),
    (
        "Smoke and water",
        &[
            "smoke-column",
            "steam",
            "poison-cloud",
            "fountain",
            "splash",
            "waterfall-mist",
            "dust-wind",
            "landing-dust",
        ],
    ),
    (
        "Fun",
        &["coin-sparkle", "level-up", "hearts", "bubbles", "fireworks"],
    ),
];

/// Layers to begin with: what each is called, and where it is taken from.
const PARTS: [(&str, &str, &str); 18] = [
    ("Flames", "campfire", "Flames"),
    ("Smoke", "campfire", "Smoke"),
    ("Sparks", "campfire", "Sparks"),
    ("Glow", "campfire", "Shimmer"),
    ("Flash", "explosion", "Flash"),
    ("Fireball", "explosion", "Fireball"),
    ("Wave", "explosion", "Wave"),
    ("Pieces", "explosion", "Pieces"),
    ("Streaks", "fireworks", "Rays"),
    ("Lightning", "electric-arc", "Arc"),
    ("Spirals", "healing", "Spirals"),
    ("Circle of signs", "magic-circle", "Circle"),
    ("Rays", "magic-circle", "Rays"),
    ("Stars", "level-up", "Stars"),
    ("Leaves", "falling-leaves", "Leaves"),
    ("Snow", "snow-flurry", "Flakes"),
    ("Drops", "fountain", "Drops"),
    ("Bubbles", "bubbles", "Bubbles"),
];

fn group_icon(name: &str) -> &'static str {
    match name {
        "picture" => icon::SPARK,
        "amount and time" => icon::SPEED,
        "where they start" => icon::MOVE,
        "movement" => icon::WIND,
        _ => icon::LOOK,
    }
}

/// How far the bar of a setting goes. More can be typed.
fn reach(name: &str, (low, high): (f32, f32)) -> (f32, f32) {
    let most = match name {
        "rate" | "burst" => 120.0,
        "size" | "wide" | "drag" => 8.0,
        "life" | "lasts" => 10.0,
        "start" | "trail" | "stir_speed" | "stir_size" => 4.0,
        "long" => 8.0,
        "reach" | "glow" => 20.0,
        "tall" | "raise" => 6.0,
        "speed" => 16.0,
        "outward" => 10.0,
        "stir" | "soft" => 2.0,
        "swirl" | "spin" => 720.0,
        "pull" | "weight" => 3.0,
        _ => high,
    };
    (
        low.max(if name == "raise" { -2.0 } else { -most }),
        high.min(most),
    )
}

fn unit(name: &str) -> &'static str {
    match name {
        "size" | "wide" | "tall" | "raise" | "reach" | "stir" | "stir_size" | "soft" => " m",
        "life" | "start" | "lasts" | "trail" => " s",
        "speed" | "outward" => " m/s",
        "spread" => "°",
        "swirl" | "spin" => "°/s",
        _ => "",
    }
}

impl Editor {
    pub fn open_effect(&mut self, name: &str) {
        let p = &mut self.effects;
        if p.name != name {
            (p.name, p.layer, p.alone, p.flies, p.rename) = (name.into(), None, false, None, None);
            self.stage.anew();
        }
        let p = &mut self.effects;
        (p.clock, p.playing) = (0.0, true);
    }

    /// Time goes on for the effect on the stage.
    pub(super) fn effects_step(&mut self, dt: f32, doc: &Doc) {
        let p = &mut self.effects;
        let Some(e) = doc.effects.get(&p.name) else {
            return;
        };
        if p.playing {
            p.clock += dt * p.speed;
            if !e.endless && p.clock > e.whole() + if p.again { 0.5 } else { 0.0 } {
                (p.clock, p.playing) = if p.again {
                    (0.0, true)
                } else {
                    (e.whole(), false)
                };
            }
        }
        let only = p.layer.clone().filter(|_| p.alone);
        if p.shown
            .as_ref()
            .is_none_or(|(from, o, _)| !Arc::ptr_eq(from, &e) || *o != only)
        {
            let shown = match &only {
                Some(name) => {
                    let mut one = (*e).clone();
                    one.layers.iter_mut().for_each(|l| l.on = l.name == *name);
                    Arc::new(one)
                }
                None => e.clone(),
            };
            p.shown = Some((e.clone(), only, shown));
        }
        let flying = p.flies.unwrap_or(e.flies);
        self.stage.show_effect(&e, p.back, flying);
        self.stage.effects = p
            .shown
            .iter()
            .map(|s| on_stage(s.2.clone(), p.clock, flying))
            .collect();
    }

    pub(super) fn effects_keys(&mut self, ui: &Ui, doc: &mut Doc) {
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            let _ = doc.effects.undo(&self.effects.name, true);
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            let _ = doc.effects.undo(&self.effects.name, false);
        }
        if hit(Modifiers::NONE, Key::Space) {
            self.effects.playing = !self.effects.playing;
        }
    }

    pub(super) fn effects_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        if !self.effects.asked {
            self.effects.asked = true;
            pictures::prepare();
        }
        if self.effects.sheet.is_none() {
            self.effects.sheet = mini::sheet(ui.ctx());
        }
        if doc.effects.get(&self.effects.name).is_none() {
            self.open_effect("campfire");
        }
        let Some(old) = doc.effects.get(&self.effects.name) else {
            return;
        };
        let mut e = (*old).clone();

        let wide = if body.width() > 1000.0 { 244.0 } else { 148.0 };
        let left = Rect::from_min_max(
            body.min + Vec2::splat(14.0),
            pos2(body.left() + 14.0 + wide, body.bottom() - 14.0),
        );
        let right = Rect::from_min_max(
            pos2(body.right() - 358.0, body.top() + 14.0),
            body.max - Vec2::splat(14.0),
        );
        let tall =
            (84.0 + 30.0 * (e.layers.len() + 1) as f32).min((body.height() * 0.42).max(150.0));
        let time = Rect::from_min_max(
            pos2(left.right() + 14.0, body.bottom() - 14.0 - tall),
            pos2(right.left() - 14.0, body.bottom() - 14.0),
        );
        self.stage.beside =
            ((left.right() - body.left()) - (body.right() - right.left())) * 0.5 / body.height();
        self.stage.above = (body.bottom() - time.top()) * 0.5 / body.height();
        self.turntable(ui, body);

        self.stage_words(
            ui,
            Rect::from_min_max(
                pos2(time.left(), body.top() + 14.0),
                pos2(time.right(), time.top()),
            ),
            &e,
        );
        self.effect_cards(ui, left, doc);
        self.effect_layers(ui, time, &mut e);

        w::float(ui, &c, right, 24.0);
        let inside = right.shrink2(vec2(12.0, 10.0));
        let chosen = self
            .effects
            .layer
            .as_ref()
            .and_then(|n| e.layers.iter().position(|l| l.name == *n));
        match chosen {
            Some(i) => {
                let top = self.layer_head(ui, right, &mut e, i);
                let place = Rect::from_min_max(pos2(inside.left(), top), inside.max);
                if let Some(l) = self
                    .effects
                    .layer
                    .as_ref()
                    .and_then(|n| e.layers.iter_mut().find(|l| l.name == *n))
                {
                    let sheet = self.effects.sheet.clone();
                    w::column(ui, "layer settings", place, |ui| {
                        drop(ui.push_id(l.name.clone(), |ui| {
                            layer_settings(ui, &c, l, sheet.as_ref())
                        }))
                    });
                }
            }
            None => w::column(ui, "effect settings", inside, |ui| {
                effect_settings(ui, &c, doc, &mut e, actions)
            }),
        }
        // Another effect may have been chosen in the meantime.
        if e != *old && self.effects.pull.is_none_or(|p| p.0 != Grip::Head) {
            match e.check() {
                Ok(()) => doc.effects.edit(&self.effects.name, e),
                Err(e) => actions.push(Action::Note(format!("That can't be done: {e}"))),
            }
        }
        self.effect_head(ui, head, doc, actions);
        let busy = ui.ctx().input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        if !busy && let Err(e) = doc.effects.commit(&self.effects.name) {
            actions.push(Action::Note(e));
        }
    }

    /// The name, and what can be done with the whole effect.
    fn effect_head(&mut self, ui: &mut Ui, head: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        let y = head.center().y;
        let name = self.effects.name.clone();
        let own = doc.effects.is_own(&name);
        // Undo and redo, at the right as on every page.
        let r = Rect::from_min_max(
            pos2(head.right() - 92.0, y - 23.0),
            pos2(head.right(), y + 23.0),
        );
        ui.painter().rect_filled(r, round(23.0), c.panel);
        let (back, again) = doc.effects.can(&name);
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
            ) && let Err(e) = doc.effects.undo(&name, i == 1)
            {
                actions.push(Action::Note(e));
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
            "Add to scene",
        );
        if a.on_hover_text("Put it in front of the camera of the open scene")
            .clicked()
        {
            self.add_effect(doc, &name, actions);
        }
        let mut x = head.left();
        if let Some(t) = &mut self.effects.rename {
            let f = Rect::from_min_size(pos2(x, y - 20.0), vec2(220.0, 40.0));
            let a = w::field(
                ui,
                &Palette { fill: c.panel, ..c },
                f,
                t,
                "Name of this effect",
                None,
            );
            if !a.has_focus() && !a.lost_focus() {
                a.request_focus();
            }
            if a.lost_focus() {
                let new = crate::surface::tidy_name(t.trim());
                let keep = !ui.input(|i| i.key_pressed(Key::Escape));
                self.effects.rename = None;
                if keep && !new.is_empty() && new != name {
                    self.name_effect(doc, &name, &new, actions);
                }
            }
            return;
        }
        let words = spoken(&name);
        let g = look::galley(
            ui.painter(),
            &words,
            21.0,
            650.0,
            c.ink,
            (q.left() - x - 120.0).max(60.0),
        );
        let title = Rect::from_min_size(pos2(x, y - g.size().y * 0.5), g.size());
        ui.painter().galley(title.min, g, c.ink);
        x = title.right() + 8.0;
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
            "More about this effect",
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
            if w::row(ui, &c, "Make a copy", Some(icon::COPY), "", "", false) {
                let new = doc.effects.free_name(&name);
                if let Some(e) = doc.effects.get(&name) {
                    match doc.effects.save(&new, (*e).clone()) {
                        Ok(()) => self.open_effect(&new),
                        Err(e) => actions.push(Action::Note(e)),
                    }
                }
            }
            if w::row(
                ui,
                &c,
                "Another name",
                Some(icon::SCRIPT),
                "",
                if own {
                    ""
                } else {
                    "A copy of it gets this name"
                },
                false,
            ) {
                self.effects.rename = Some(name.clone());
            }
            if own {
                let ready = ready::get(&name).is_some();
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
                    actions.push(Action::Note(match doc.effects.remove(&name) {
                        Ok(()) if ready => {
                            format!("{} is as it came with the engine", spoken(&name))
                        }
                        Ok(()) => format!("{} is gone", spoken(&name)),
                        Err(e) => e,
                    }));
                }
            }
        });
    }

    fn name_effect(&mut self, doc: &mut Doc, old: &str, new: &str, actions: &mut Vec<Action>) {
        if doc.effects.get(new).is_some() {
            return actions.push(Action::Note(format!(
                "There is already an effect called {}",
                spoken(new)
            )));
        }
        let Some(e) = doc.effects.get(old) else {
            return;
        };
        let was_own = doc.effects.is_own(old);
        if let Err(e) = doc.effects.save(new, (*e).clone()) {
            return actions.push(Action::Note(e));
        }
        if was_own {
            let _ = doc.effects.remove(old);
            // What shows it in the open scene follows. Scripts and other scenes name it on their own.
            let these: Vec<Object> = doc
                .scene
                .objects
                .iter()
                .filter(|o| o.effect.as_deref() == Some(old))
                .cloned()
                .collect();
            for mut o in these {
                o.effect = Some(new.into());
                doc.edit_live(o);
            }
            doc.commit();
        }
        self.open_effect(new);
        self.effects.own = true;
    }

    fn add_effect(&mut self, doc: &mut Doc, name: &str, actions: &mut Vec<Action>) {
        let up = doc.effects.get(name).map_or(0.0, |e| e.height);
        // On the ground before the camera, or as high as it usually is.
        let turn = self.view().rot * Vec3::NEG_Z;
        let eye = self.eye;
        let ground = if turn.y < -0.12 {
            eye + turn * ((eye.y / -turn.y).min(9.0))
        } else {
            eye + Vec3::new(turn.x, 0.0, turn.z).normalize_or(Vec3::NEG_Z) * 5.0
        };
        let o = Object {
            name: spoken(name),
            shape: Shape::None,
            size: [0.5; 3],
            effect: Some(name.into()),
            position: [0.0; 3],
            solid: false,
            ..Default::default()
        };
        match self.add(doc, o, Some(Vec3::new(ground.x, up - 1.0, ground.z))) {
            Ok(()) => {
                self.next_desk = Some(Desk::Scene);
                actions.push(Action::Note(format!("{} is in the scene", spoken(name))));
            }
            Err(e) => actions.push(Action::Note(e)),
        }
    }

    /// What it is at the left, and the place behind it at the right.
    fn stage_words(&mut self, ui: &mut Ui, r: Rect, e: &Effect) {
        let c = self.colours;
        let day = self.effects.back == Back::Day;
        let (ink, soft) = if day {
            (Color32::from_gray(0x14), Color32::from_gray(0x38))
        } else {
            (Color32::WHITE, Color32::from_gray(0xb8))
        };
        let p = ui.painter().clone();
        let room = (r.width() - 250.0).max(120.0);
        let t = look::lines(
            &p,
            r.min + vec2(4.0, 4.0),
            Align2::LEFT_TOP,
            &e.about,
            14.5,
            450.0,
            ink,
            room,
        );
        let cost = e.cost();
        let at = pos2(r.left() + 4.0, t.bottom() + 18.0);
        let part = (cost.part() / 1.0).clamp(0.02, 1.0);
        let tone = if part < 0.4 {
            w::LEAF
        } else if part < 0.8 {
            ORANGE
        } else {
            w::RED
        };
        let bar = Rect::from_min_size(at - vec2(0.0, 2.5), vec2(64.0, 5.0));
        p.rect_filled(bar, round(2.5), soft.gamma_multiply(0.3));
        p.rect_filled(
            Rect::from_min_size(bar.min, vec2(64.0 * part, 5.0)),
            round(2.5),
            tone,
        );
        let words = format!(
            "{}, {} particles",
            spoken(cost.words()),
            w::plain(cost.particles.ceil(), 0)
        );
        let t = look::text(
            &p,
            pos2(bar.right() + 9.0, at.y),
            Align2::LEFT_CENTER,
            &words,
            13.0,
            500.0,
            soft,
        );
        ui.interact(bar.union(t), ui.scope_id().with("weight"), Sense::hover()).on_hover_ui(|ui| w::tip(ui, &c, "How much work it is for the graphics card. Few and small particles are light, many large ones over each other are heavy"));

        // The place around it.
        let q = Rect::from_min_size(pos2(r.right() - 190.0, r.top()), vec2(190.0, 46.0));
        w::float(ui, &c, q, 23.0);
        let all = [
            ("Dark room", icon::CUBE, Back::Studio),
            ("Night", icon::MOON, Back::Night),
            ("Day", icon::SUN, Back::Day),
        ];
        for (i, (name, path, b)) in all.into_iter().enumerate() {
            if w::tool(
                ui,
                &c,
                pos2(q.left() + 25.0 + i as f32 * 40.0, q.center().y),
                name,
                "",
                path,
                self.effects.back == b,
            ) {
                self.effects.back = b;
            }
        }
        let flying = self.effects.flies.unwrap_or(e.flies);
        ui.painter().vline(
            q.right() - 48.0,
            q.y_range().shrink(12.0),
            Stroke::new(1.0, c.dots.gamma_multiply(0.6)),
        );
        if w::tool(
            ui,
            &c,
            pos2(q.right() - 25.0, q.center().y),
            "Let it fly around",
            "",
            icon::LOOP,
            flying,
        ) {
            self.effects.flies = Some(!flying);
        }
    }

    fn effect_cards(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let inside = r.shrink2(vec2(12.0, 12.0));
        w::field(
            ui,
            &c,
            Rect::from_min_size(inside.min, vec2(inside.width(), 38.0)),
            &mut self.effects.find,
            "Find an effect",
            Some(icon::SEARCH),
        );
        let chips = Rect::from_min_size(inside.min + vec2(0.0, 48.0), vec2(inside.width(), 100.0));
        let used = ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                let p = &mut self.effects;
                if super::scene::chip(ui, &c, "All", p.group.is_none() && !p.own) {
                    (p.group, p.own) = (None, false);
                }
                for (g, _) in GROUPS {
                    if super::scene::chip(ui, &c, g, p.group == Some(g)) {
                        (p.group, p.own) = (Some(g), false);
                    }
                }
                if super::scene::chip(ui, &c, "Yours", p.own) {
                    (p.group, p.own) = (None, true);
                }
            });
        });
        let words = self.effects.find.trim().to_lowercase();
        let these = self
            .effects
            .group
            .and_then(|g| GROUPS.iter().find(|x| x.0 == g))
            .map(|g| g.1);
        let all: Vec<(String, Arc<Effect>)> = doc
            .effects
            .names()
            .into_iter()
            .filter_map(|n| Some((doc.effects.get(&n)?, n)))
            .map(|(e, n)| (n, e))
            .filter(|(n, e)| {
                if !words.is_empty() {
                    return n.replace('-', " ").contains(&words)
                        || e.about.to_lowercase().contains(&words);
                }
                if self.effects.own {
                    doc.effects.is_own(n)
                } else {
                    these.is_none_or(|t| t.contains(&n.as_str()))
                }
            })
            .collect();
        let place = Rect::from_min_max(
            pos2(inside.left(), used.response.rect.bottom() + 10.0),
            r.max - vec2(6.0, 10.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical().id_salt(("effects", self.effects.group, self.effects.own)).auto_shrink(false).show(ui, |ui| {
                let room = ui.available_width() - 8.0;
                let n = if room > 180.0 { 2 } else { 1 };
                let side = (room - 8.0 * (n - 1) as f32) / n as f32;
                let step = vec2(side + 8.0, side * 0.92 + 32.0);
                let count = all.len() + 1;
                let (whole, _) = ui.allocate_exact_size(vec2(room, count.div_ceil(n) as f32 * step.y), Sense::hover());
                let at = |i: usize| Rect::from_min_size(whole.min + vec2((i % n) as f32 * step.x, (i / n) as f32 * step.y), vec2(side, side * 0.92 + 24.0));
                if w::card(ui, &c, at(0), "New", None, icon::PLUS, false, Sense::click()).on_hover_text("An effect of your own, beginning with one layer").clicked() {
                    self.new_effect(doc);
                }
                for (i, (name, e)) in all.iter().enumerate() {
                    let q = at(i + 1);
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let on = self.effects.name == *name;
                    let frame = match self.effects.frames.get(name) {
                        Some((from, f)) if Arc::ptr_eq(from, e) => *f,
                        _ => {
                            let f = e.frame();
                            self.effects.frames.insert(name.clone(), (e.clone(), f));
                            f
                        }
                    };
                    // Not all of them at the same moment.
                    let time = self.time + i as f64 * 0.37;
                    if self.small(ui, q, &spoken(name), e, frame, time, on).on_hover_ui(|ui| w::tip(ui, &c, &e.about)).clicked() {
                        self.open_effect(name);
                    }
                }
                if all.is_empty() {
                    let words = if self.effects.own && words.is_empty() { "Nothing of your own yet. Change any effect, and the changed one is yours." } else { "No effect is called that. Ask AI to make it." };
                    look::lines(ui.painter(), pos2(whole.left() + 4.0, at(1).bottom() + 10.0), Align2::LEFT_TOP, words, 13.5, 450.0, c.muted, room - 8.0);
                }
            });
        });
    }

    /// A card on which the effect moves.
    #[allow(clippy::too_many_arguments)]
    fn small(
        &self,
        ui: &Ui,
        r: Rect,
        name: &str,
        e: &Effect,
        frame: (f32, f32),
        time: f64,
        on: bool,
    ) -> egui::Response {
        let a = w::card(ui, &self.colours, r, name, None, "", on, Sense::click());
        let q = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 24.0));
        let corner = (q.height() * 0.18).clamp(10.0, 18.0);
        let p = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
        p.rect_filled(
            q,
            round(corner),
            if self.colours.dark {
                Color32::from_rgb(0x0d, 0x0d, 0x10)
            } else {
                Color32::from_rgb(0x17, 0x17, 0x1c)
            },
        );
        if let Some(sheet) = &self.effects.sheet {
            p.add(Form::mesh(mini::draw(
                e,
                mini::age(e, time),
                frame,
                q,
                sheet,
            )));
            // Once more as the corners, which the picture would fill.
            corners(&p, q, corner, self.colours.panel);
        } else {
            look::icon(
                &p,
                icon::SPARK,
                q.center(),
                24.0,
                1.6,
                Color32::from_gray(0x60),
            );
        }
        let ring = if on { 1.0 } else { look::lit(ui, &a) * 0.55 };
        if ring > 0.0 {
            p.rect_stroke(
                q,
                round(corner),
                Stroke::new(3.0, ORANGE.gamma_multiply(ring)),
                StrokeKind::Inside,
            );
        }
        a
    }

    fn new_effect(&mut self, doc: &mut Doc) {
        let name = doc.effects.free_name("my-effect");
        let mut e = Effect {
            about: "My own effect".into(),
            endless: true,
            ..Default::default()
        };
        e.layers.extend(
            ready::get("campfire")
                .and_then(|c| c.layers.iter().find(|l| l.name == "Sparks").cloned()),
        );
        if doc.effects.save(&name, e).is_ok() {
            self.open_effect(&name);
            self.effects.layer = Some("Sparks".into());
        }
    }

    /// The name of a layer and what can be done with it. Gives back where its settings begin.
    fn layer_head(&mut self, ui: &mut Ui, r: Rect, e: &mut Effect, i: usize) -> f32 {
        let c = self.colours;
        let y = r.top() + 34.0;
        let back = look::round_button(
            ui,
            &c,
            "The whole effect",
            pos2(r.left() + 30.0, y),
            36.0,
            icon::LEFT,
            Some(c.fill),
        );
        if back
            .on_hover_ui(|ui| w::tip(ui, &c, "The whole effect: length, sound, light"))
            .clicked()
        {
            (self.effects.layer, self.effects.alone) = (None, false);
            return r.top() + 64.0;
        }
        let mut name = e.layers[i].name.clone();
        ui.push_id(i, |ui| {
            w::field(
                ui,
                &Palette { fill: c.panel, ..c },
                Rect::from_min_max(
                    pos2(r.left() + 50.0, y - 19.0),
                    pos2(r.right() - 132.0, y + 19.0),
                ),
                &mut name,
                "Name",
                None,
            )
        });
        if name != e.layers[i].name && !e.layers.iter().any(|l| l.name == name) {
            (e.layers[i].name, self.effects.layer) = (name.clone(), Some(name));
        }
        let at = |n: f32| pos2(r.right() - 28.0 - n * 36.0, y);
        if w::tool(
            ui,
            &c,
            at(2.0),
            "Show only this layer",
            "",
            icon::EYE,
            self.effects.alone,
        ) {
            self.effects.alone = !self.effects.alone;
        }
        if w::tool_if(
            ui,
            &c,
            at(1.0),
            "Duplicate",
            "",
            icon::COPY,
            e.layers.len() < MAX_LAYERS,
        ) {
            let mut l = e.layers[i].clone();
            l.name = free(e, &l.name);
            self.effects.layer = Some(l.name.clone());
            e.layers.insert(i + 1, l);
        } else if w::tool(ui, &c, at(0.0), "Delete", "", icon::TRASH, false) {
            e.layers.remove(i);
            self.effects.layer = None;
            self.effects.alone = false;
        }
        r.top() + 64.0
    }

    /// When each layer is there, with a line for the moment that is shown.
    fn effect_layers(&mut self, ui: &mut Ui, r: Rect, e: &mut Effect) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        let y = r.top() + 29.0;
        let playing = self.effects.playing;
        let (words, path) = if playing {
            ("Pause", icon::PAUSE)
        } else {
            ("Play", icon::PLAY)
        };
        if look::round_button(
            ui,
            &c,
            words,
            pos2(r.left() + 32.0, y),
            38.0,
            path,
            Some(ORANGE),
        )
        .on_hover_ui(|ui| w::tip(ui, &c, &format!("{words}   Space")))
        .clicked()
        {
            self.effects.playing = !playing;
            if !playing && !e.endless && self.effects.clock >= e.whole() {
                self.effects.clock = 0.0;
            }
        }
        if w::tool(
            ui,
            &c,
            pos2(r.left() + 76.0, y),
            "From the start",
            "",
            icon::AGAIN,
            false,
        ) {
            (self.effects.clock, self.effects.playing) = (0.0, true);
        }
        if w::tool(
            ui,
            &c,
            pos2(r.left() + 116.0, y),
            "Again and again",
            "",
            icon::LOOP,
            self.effects.again,
        ) {
            self.effects.again = !self.effects.again;
        }
        let bar = Rect::from_min_max(
            pos2(r.left() + 142.0, y - 15.0),
            pos2(r.right() - 14.0, y + 15.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                let speeds = [
                    (0.1, "Tenth speed"),
                    (0.25, "Quarter speed"),
                    (0.5, "Half speed"),
                    (1.0, "Full speed"),
                    (2.0, "Double speed"),
                ];
                let now = speeds
                    .iter()
                    .find(|s| s.0 == self.effects.speed)
                    .map_or("Full speed", |s| s.1);
                let a = w::pick(ui, &c, now, None);
                w::menu(&c, &a, 160.0, |ui| {
                    for (v, name) in speeds {
                        if w::entry(ui, &c, name, "", v == self.effects.speed) {
                            self.effects.speed = v;
                        }
                    }
                });
                look::text(
                    ui.painter(),
                    pos2(ui.cursor().left() + 6.0, bar.center().y),
                    Align2::LEFT_CENTER,
                    &format!("{:.2} s", self.effects.clock),
                    14.0,
                    600.0,
                    c.ink,
                );
            });
        });
        let (a, _) = look::pill(
            ui,
            &c,
            pos2(r.right() - 12.0, y - 18.0),
            true,
            36.0,
            Kind::Main,
            Some(icon::PLUS),
            "Layer",
        );
        if e.layers.len() < MAX_LAYERS {
            self.more_layers(&a, e);
        } else if a.hovered() {
            a.on_hover_ui(|ui| w::tip(ui, &c, "An effect has at most 12 layers"));
        }

        // Seconds from the left to the right. They stay while something is pulled.
        if self.effects.pull.is_none() {
            let long = e.whole().max(e.seconds);
            self.effects.span = (long * 1.06).max(0.2);
        }
        let span = self.effects.span;
        let names = (r.width() * 0.26).clamp(96.0, 160.0);
        let track = Rect::from_min_max(
            pos2(r.left() + 14.0 + names, r.top() + 56.0),
            pos2(r.right() - 22.0, r.bottom() - 10.0),
        );
        let x = |t: f32| track.left() + t / span * track.width();
        // The moment now. An endless effect goes round within its last stretch.
        let clock = self.effects.clock;
        let now = if !e.endless || clock <= span {
            clock.min(span)
        } else {
            let s = e.seconds.min(span);
            span - s + (clock - span) % s
        };

        // Seconds, which are also the handle for the moment.
        let ruler = Rect::from_min_size(track.min, vec2(track.width(), 18.0));
        let a = ui.interact(
            ruler.expand2(vec2(6.0, 2.0)),
            ui.scope_id().with("moment"),
            Sense::click_and_drag(),
        );
        if a.is_pointer_button_down_on()
            && let Some(m) = a.interact_pointer_pos()
        {
            self.effects.clock = ((m.x - track.left()) / track.width() * span).clamp(0.0, span);
            (self.effects.playing, self.effects.pull) = (false, Some((Grip::Head, 0.0, 0.0)));
        } else if matches!(self.effects.pull, Some((Grip::Head, ..))) {
            self.effects.pull = None;
        }
        if a.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let step = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0]
            .into_iter()
            .find(|s| s / span * track.width() > 46.0)
            .unwrap_or(30.0);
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

        let rows = Rect::from_min_max(
            pos2(r.left() + 8.0, ruler.bottom() + 4.0),
            pos2(r.right() - 6.0, r.bottom() - 8.0),
        );
        let mut choose = None;
        let mut swap = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rows), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt("layers").auto_shrink(false).show(ui, |ui| {
                let (whole, _) = ui.allocate_exact_size(vec2(rows.width() - 8.0, 30.0 * (e.layers.len() + 1) as f32), Sense::hover());
                let line = |i: usize| Rect::from_min_size(whole.min + vec2(0.0, i as f32 * 30.0), vec2(whole.width(), 28.0));
                // The effect as a whole.
                let q = line(0);
                let all = look::tap(ui, "The whole effect, in the timeline", Rect::from_min_max(q.min, pos2(track.left() - 6.0, q.bottom())));
                let p = ui.painter().clone();
                let on = self.effects.layer.is_none();
                p.rect_filled(all.rect, round(9.0), if on { ORANGE.gamma_multiply(0.18) } else { c.fill.gamma_multiply(look::lit(ui, &all)) });
                look::icon(&p, icon::SPARK, pos2(q.left() + 15.0, q.center().y), 15.0, 1.9, if on { ORANGE } else { c.ink });
                look::short(&p, pos2(q.left() + 30.0, q.center().y), "Whole effect", 13.5, 600.0, c.ink, all.rect.width() - 34.0);
                if all.clicked() {
                    choose = Some(None);
                }
                let end = x(e.seconds).min(track.right() + 6.0);
                let b = Rect::from_min_max(pos2(track.left(), q.top() + 8.0), pos2(end.max(track.left() + 4.0), q.bottom() - 8.0));
                p.rect_filled(b, round(6.0), c.ink.gamma_multiply(if c.dark { 0.28 } else { 0.16 }));
                let edge = |x: f32, q: Rect| Rect::from_min_max(pos2(x - 5.0, q.top()), pos2(x + 7.0, q.bottom()));
                if let Some(v) = self.grip(ui, edge(b.right(), q), Grip::Length, e.seconds, span / track.width(), if e.endless { "How long one round is" } else { "How long new particles come" }) {
                    e.seconds = v.clamp(0.05, 60.0);
                }
                p.rect_filled(Rect::from_center_size(pos2(b.right() - 2.5, b.center().y), vec2(3.0, 9.0)), round(1.5), c.panel);

                let (count, long) = (e.layers.len(), e.seconds);
                for (i, l) in e.layers.iter_mut().enumerate() {
                    let q = line(i + 1);
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let on = self.effects.layer.as_deref() == Some(l.name.as_str());
                    let name = Rect::from_min_max(q.min, pos2(track.left() - 6.0, q.bottom()));
                    let a = ui.interact(name, ui.scope_id().with(("layer", i)), Sense::click_and_drag());
                    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Layer {}", l.name)));
                    p.rect_filled(name, round(9.0), if on { ORANGE.gamma_multiply(0.18) } else { c.fill.gamma_multiply(look::lit(ui, &a)) });
                    let eye = look::tap(ui, &format!("Show or hide layer {i}"), Rect::from_min_size(name.min, vec2(28.0, 28.0)));
                    look::icon(&p, if l.on { icon::EYE } else { icon::HIDDEN }, pos2(name.left() + 15.0, name.center().y), 15.0, 1.9, if l.on { c.ink } else { c.muted });
                    look::short(&p, pos2(name.left() + 30.0, name.center().y), &l.name, 13.5, if on { 600.0 } else { 480.0 }, if l.on { c.ink } else { c.muted }, name.width() - 34.0);
                    if eye.clicked() {
                        l.on = !l.on;
                    } else if a.clicked() {
                        choose = Some(Some(l.name.clone()));
                    }
                    if a.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        // Past the middle of its neighbour they change places.
                        if let Some(m) = a.interact_pointer_pos() {
                            if m.y < q.top() - 8.0 && i > 0 {
                                swap = Some((i, i - 1));
                            } else if m.y > q.bottom() + 8.0 && i + 1 < count {
                                swap = Some((i, i + 1));
                            }
                        }
                    }
                    a.on_hover_ui(|ui| w::tip(ui, &c, "Pull it up or down to change what is in front. The lowest is in front of all"));
                    if let Some(n) = self.layer_bar(ui, &p, q, track, span, l, i, long, on) {
                        choose = Some(Some(n));
                    }
                }
            });
        });
        if let Some((a, b)) = swap {
            e.layers.swap(a, b);
        }
        if let Some(l) = choose {
            if l.is_none() {
                self.effects.alone = false;
            }
            self.effects.layer = l;
        }
        // The line of the moment, over everything.
        let at = x(now).clamp(track.left(), track.right());
        let p = ui.painter();
        p.vline(
            at,
            egui::Rangef::new(ruler.top() + 10.0, r.bottom() - 10.0),
            Stroke::new(2.0, ORANGE),
        );
        p.circle_filled(pos2(at, ruler.top() + 9.0), 5.5, ORANGE);
    }

    /// The bar of one layer: new particles come along the full part, and the last ones live on along the pale one.
    #[allow(clippy::too_many_arguments)]
    fn layer_bar(
        &mut self,
        ui: &Ui,
        p: &Painter,
        q: Rect,
        track: Rect,
        span: f32,
        l: &mut Layer,
        i: usize,
        long: f32,
        on: bool,
    ) -> Option<String> {
        let c = self.colours;
        let x = |t: f32| (track.left() + t / span * track.width()).min(track.right() + 6.0);
        let once = l.rate <= 0.0;
        let births = if once {
            0.0
        } else if l.lasts > 0.0 {
            l.lasts
        } else {
            (long - l.start).max(0.0)
        };
        let (from, until, end) = (
            x(l.start),
            x(l.start + births),
            x(l.start + births + l.life),
        );
        let whole = Rect::from_min_max(
            pos2(from, q.top() + 3.0),
            pos2(end.max(from + 10.0), q.bottom() - 3.0),
        );
        let full = Rect::from_min_max(whole.min, pos2(until.max(from + 5.0), whole.bottom()));
        let a = ui.interact(
            whole,
            ui.scope_id().with(("bar", i)),
            Sense::click_and_drag(),
        );
        let fade = if l.on { 1.0 } else { 0.35 };
        let tone = w::paint(crate::scene::Rgb::from_linear(l.colors.at(0.35)));
        // So that white and black ones can be seen on every panel.
        let tone = look::mix(
            tone,
            if c.dark {
                Color32::from_gray(0x90)
            } else {
                Color32::from_gray(0x80)
            },
            0.18,
        );
        p.rect_filled(whole, round(8.0), tone.gamma_multiply(0.26 * fade));
        p.rect_filled(
            full,
            round(if full.width() > 16.0 { 8.0 } else { 3.0 }),
            tone.gamma_multiply(0.85 * fade),
        );
        if full.width() > 24.0 {
            let end = |t: f32| {
                w::paint(crate::scene::Rgb::from_linear(l.colors.at(t))).gamma_multiply(fade)
            };
            p.rect_filled(full, round(8.0), end(0.0));
            p.rect_filled(
                Rect::from_min_max(pos2(full.center().x, full.top()), full.max),
                round(8.0),
                end(1.0),
            );
            ribbon(p, full.shrink2(vec2(8.0, 0.0)), &l.colors, None);
            if !l.on {
                p.rect_filled(full, round(8.0), c.panel.gamma_multiply(0.6));
            }
        }
        if on || a.hovered() {
            p.rect_stroke(
                whole.expand(1.0),
                round(9.0),
                Stroke::new(if on { 2.0 } else { 1.0 }, ORANGE),
                StrokeKind::Inside,
            );
        }
        let scale = span / track.width();
        if let Some(v) = self.pulled(&a, Grip::Start(i), l.start, scale) {
            l.start = v.clamp(0.0, 30.0);
        }
        if a.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let clicked = a.clicked();
        a.on_hover_ui(|ui| w::tip(ui, &c, "Pull it to begin sooner or later"));
        let edge = |x: f32| Rect::from_min_max(pos2(x - 6.0, q.top()), pos2(x + 6.0, q.bottom()));
        if !once && (until - end).abs() > 11.0 && until > from + 8.0 {
            if let Some(v) = self.grip(
                ui,
                edge(until),
                Grip::Lasts(i),
                births,
                scale,
                "How long new ones come",
            ) {
                // Up to the end of the effect is the usual, and stays so when that changes.
                l.lasts = if (l.start + v - long).abs() < scale * 6.0 {
                    0.0
                } else {
                    v.clamp(0.02, 60.0)
                };
            }
            p.rect_filled(
                Rect::from_center_size(pos2(until - 4.0, whole.center().y), vec2(3.0, 10.0)),
                round(1.5),
                Color32::WHITE,
            );
        }
        if let Some(v) = self.grip(
            ui,
            edge(whole.right()),
            Grip::Life(i),
            l.life,
            scale,
            "How long each one lives",
        ) {
            l.life = v.clamp(0.03, 30.0);
        }
        p.rect_filled(
            Rect::from_center_size(pos2(whole.right() - 4.0, whole.center().y), vec2(3.0, 10.0)),
            round(1.5),
            c.ink.gamma_multiply(0.55),
        );
        clicked.then(|| l.name.clone())
    }

    /// An edge to pull. Gives back the new value.
    fn grip(
        &mut self,
        ui: &Ui,
        r: Rect,
        what: Grip,
        v: f32,
        scale: f32,
        about: &str,
    ) -> Option<f32> {
        let a = ui.interact(r, ui.scope_id().with(format!("{what:?}")), Sense::drag());
        if a.hovered() || a.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let new = self.pulled(&a, what, v, scale);
        let c = self.colours;
        a.on_hover_ui(|ui| w::tip(ui, &c, about));
        new
    }
    fn pulled(&mut self, a: &egui::Response, what: Grip, v: f32, scale: f32) -> Option<f32> {
        let m = a.interact_pointer_pos()?;
        if a.drag_started() {
            self.effects.pull = Some((what, v, m.x));
        }
        let (_, old, from) = self.effects.pull.filter(|p| p.0 == what)?;
        if a.drag_stopped() {
            self.effects.pull = None;
        }
        a.dragged()
            .then(|| ((old + (m.x - from) * scale) * 100.0).round() / 100.0)
    }

    /// Ready layers to add, each moving on a card.
    fn more_layers(&mut self, a: &egui::Response, e: &mut Effect) {
        let c = self.colours;
        if self.effects.parts.is_empty() {
            self.effects.parts = PARTS
                .iter()
                .filter_map(|(name, from, layer)| {
                    let one = mini::alone(&*ready::get(from)?, layer)?;
                    let frame = one.frame();
                    Some((*name, one, frame))
                })
                .collect();
        }
        let chosen = w::menu(&c, a, 500.0, |ui| {
            w::title(ui, &c, "Add a layer");
            let mut chosen = None;
            let (r, n, side) = cells(ui, 0, 84.0);
            let step = vec2(side + 6.0, side + 30.0);
            let (whole, _) = ui.allocate_exact_size(
                vec2(r.width(), PARTS.len().div_ceil(n) as f32 * step.y),
                Sense::hover(),
            );
            for (i, (name, one, frame)) in self.effects.parts.iter().enumerate() {
                let q = Rect::from_min_size(
                    whole.min + vec2((i % n) as f32 * step.x, (i / n) as f32 * step.y),
                    vec2(side, side + 24.0),
                );
                if self
                    .small(ui, q, name, one, *frame, self.time + i as f64 * 0.31, false)
                    .clicked()
                {
                    chosen = Some(i);
                    ui.close();
                }
            }
            chosen
        });
        if let Some((name, one, _)) = chosen.flatten().and_then(|i| self.effects.parts.get(i)) {
            let mut l = one.layers[0].clone();
            l.name = free(e, name);
            self.effects.layer = Some(l.name.clone());
            e.layers.push(l);
            (self.effects.clock, self.effects.playing) = (0.0, true);
        }
    }
}

/// A name that no layer has yet.
fn free(e: &Effect, like: &str) -> String {
    let like = like
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    std::iter::once(like.to_string())
        .chain((2..).map(|n| format!("{like} {n}")))
        .find(|n| !e.layers.iter().any(|l| l.name == *n))
        .unwrap_or_default()
}

/// Cut the corners of a picture by painting over them.
fn corners(p: &Painter, r: Rect, radius: f32, color: Color32) {
    for (corner, sx, sy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        let middle = corner + vec2(sx, sy) * radius;
        let mut m = egui::Mesh::default();
        m.colored_vertex(corner, color);
        for i in 0..=8 {
            let t = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
            m.colored_vertex(middle - vec2(t.cos() * sx, t.sin() * sy) * radius, color);
            if i > 0 {
                m.indices.extend([0, i, i + 1]);
            }
        }
        p.add(Form::mesh(m));
    }
}

fn one_of(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut dyn Chosen) {
    let words: Vec<String> = v.all().iter().map(|(n, _)| spoken(n)).collect();
    let all: Vec<(usize, &str)> = words
        .iter()
        .enumerate()
        .map(|(i, n)| (i, n.as_str()))
        .collect();
    let mut now = v.now();
    w::choice(ui, c, name, &mut now, &all);
    if now != v.now() {
        v.set(now);
    }
    w::about(ui, c, &format!("{hint}: {}", v.all()[v.now()].1));
}

/// The pictures of particles to choose from.
fn picture(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    v: &mut dyn Chosen,
    sheet: Option<&TextureHandle>,
) {
    w::label(ui, c, name);
    let all = v.all();
    let (r, n, side) = cells(ui, all.len(), 33.0);
    for (i, (word, about)) in all.iter().enumerate() {
        let q = Rect::from_min_size(
            r.min + vec2((i % n) as f32, (i / n) as f32) * (side + 6.0),
            Vec2::splat(side),
        );
        let (a, on) = (look::tap(ui, &format!("Picture {word}"), q), v.now() == i);
        let p = ui.painter();
        p.rect_filled(
            q,
            round(12.0),
            look::mix(
                Color32::from_rgb(0x1c, 0x1c, 0x22),
                Color32::from_rgb(0x3a, 0x3a, 0x42),
                look::lit(ui, &a),
            ),
        );
        if let Some(s) = sheet {
            p.image(
                s.id(),
                q.shrink(3.0),
                mini::place(pictures::place(crate::vfx::Picture::ALL[i]).0),
                Color32::from_rgb(0xff, 0xdc, 0xb4),
            );
        }
        if on {
            p.rect_stroke(q, round(12.0), Stroke::new(2.5, ORANGE), StrokeKind::Inside);
        }
        look::focus(p, &a, q, 12.0);
        if a.clicked() {
            v.set(i);
        }
        a.on_hover_ui(|ui| w::tip(ui, c, &format!("{}: {about}", spoken(word))));
    }
}

fn layer_settings(ui: &mut Ui, c: &Palette, l: &mut Layer, sheet: Option<&TextureHandle>) {
    let now = l.clone();
    let mut usual = Layer::default();
    let usual: Vec<Option<f32>> = usual
        .all()
        .into_iter()
        .map(|s| {
            if let Knob::Number(v, _) = s.knob {
                Some(*v)
            } else {
                None
            }
        })
        .collect();
    let mut settings: Vec<_> = l
        .all()
        .into_iter()
        .zip(usual)
        .filter(|(s, _)| now.uses(s.name))
        .collect();
    while let Some(group) = settings.first().map(|s| s.0.group) {
        let rest = settings.split_off(
            settings
                .iter()
                .position(|s| s.0.group != group)
                .unwrap_or(settings.len()),
        );
        w::section(ui, c, &spoken(group), group_icon(group), true, |ui| {
            for (s, usual) in settings {
                match s.knob {
                    Knob::Number(v, all) => drop(w::slider_to(
                        ui,
                        c,
                        s.label,
                        s.about,
                        v,
                        reach(s.name, all),
                        all,
                        unit(s.name),
                        usual,
                    )),
                    Knob::Switch(v) => drop(w::switch(ui, c, s.label, s.about, v)),
                    Knob::Choice(v) if s.name == "look" => picture(ui, c, s.label, v, sheet),
                    Knob::Choice(v) => one_of(ui, c, s.label, s.about, v),
                    Knob::Way(v, most) => {
                        let old = *v;
                        w::triple(
                            ui,
                            c,
                            s.label,
                            v,
                            if most > 2.0 { 0.05 } else { 0.01 },
                            -most,
                        );
                        *v = v.map(|x| x.min(most));
                        // A direction has to point somewhere.
                        if s.name == "aim" && *v == [0.0; 3] {
                            *v = old;
                        }
                    }
                    Knob::Curve(v) => drop(curve(ui, c, s.label, s.about, v)),
                    Knob::Colours(v) => drop(colours(ui, c, s.label, s.about, v)),
                }
            }
        });
        settings = rest;
    }
}

fn effect_settings(ui: &mut Ui, c: &Palette, doc: &Doc, e: &mut Effect, actions: &mut Vec<Action>) {
    w::title(ui, c, "Whole effect");
    w::label(ui, c, "What it is");
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    w::field(ui, c, r, &mut e.about, "One sentence about it", None);
    w::section(ui, c, "Time", icon::SPEED, true, |ui| {
        w::switch(
            ui,
            c,
            "Endless",
            "It goes on until it is stopped, as a fire does",
            &mut e.endless,
        );
        w::slider_to(
            ui,
            c,
            if e.endless { "One round" } else { "Length" },
            "How long new particles come. What is born all at once comes again with every round of an endless effect",
            &mut e.seconds,
            (0.05, 10.0),
            (0.05, 60.0),
            " s",
            None,
        );
    });
    w::section(ui, c, "Sound and shaking", icon::MUSIC, true, |ui| {
        let folder = doc.sounds();
        let mut all = vec![("None".to_string(), String::new())];
        all.extend(
            crate::studio::names(&folder)
                .into_iter()
                .chain(crate::audio::files(&folder).into_iter().map(|f| f.0))
                .map(|n| {
                    (
                        n,
                        "From the music page or a file of the project".to_string(),
                    )
                }),
        );
        all.extend(
            crate::sound::SOUNDS
                .iter()
                .filter(|s| !s.endless)
                .map(|s| (s.name.to_string(), String::new())),
        );
        if let Some(i) = w::list(
            ui,
            c,
            "Sound",
            "Heard when it starts",
            if e.sound.is_empty() { "None" } else { &e.sound },
            &all,
        ) {
            e.sound = if i == 0 {
                String::new()
            } else {
                all[i].0.clone()
            };
        }
        if !e.sound.is_empty() {
            w::slider(
                ui,
                c,
                "Loudness",
                "",
                &mut e.sound_volume,
                (0.0, 2.0),
                "",
                Some(1.0),
            );
            if w::wide(ui, c, "Listen", Some(icon::PLAY), Kind::Plain) {
                actions.push(Action::Hear(e.sound.clone(), e.sound_volume));
            }
        }
        w::slider_to(
            ui,
            c,
            "Shakes the view",
            "For a player nearby: 0.1 is a bump, 1 an earthquake",
            &mut e.shake,
            (0.0, 1.5),
            (0.0, 3.0),
            "",
            Some(0.0),
        );
    });
    w::section(ui, c, "Light", icon::LAMP, true, |ui| {
        let mut lit = e.light.is_some();
        w::switch(
            ui,
            c,
            "Lights the place",
            "A lamp that burns along with it",
            &mut lit,
        );
        match &mut e.light {
            None if lit => e.light = Some(Flash::default()),
            Some(_) if !lit => e.light = None,
            None => {}
            Some(l) => {
                w::color(ui, c, "Colour", "", &mut l.color);
                w::slider_to(
                    ui,
                    c,
                    "Strength",
                    "10 is a small lamp, 100 a strong flash",
                    &mut l.strength,
                    (0.0, 100.0),
                    (0.0, 5000.0),
                    "",
                    None,
                );
                w::slider_to(
                    ui,
                    c,
                    "Reach",
                    "How far its light goes",
                    &mut l.range,
                    (0.1, 30.0),
                    (0.1, 200.0),
                    " m",
                    None,
                );
                w::slider_to(
                    ui,
                    c,
                    "Height",
                    "Above the middle of the effect",
                    &mut l.height,
                    (-2.0, 5.0),
                    (-50.0, 50.0),
                    " m",
                    None,
                );
                w::slider(
                    ui,
                    c,
                    "Flicker",
                    "",
                    &mut l.flicker,
                    (0.0, 1.0),
                    "",
                    Some(0.0),
                );
                curve(
                    ui,
                    c,
                    "Strength over its length",
                    "How bright the lamp is from the start to the end",
                    &mut l.fade,
                );
            }
        }
    });
    w::section(ui, c, "Place", icon::MOVE, true, |ui| {
        w::slider_to(
            ui,
            c,
            "Usual height",
            "How many metres above the ground it usually is",
            &mut e.height,
            (0.0, 8.0),
            (0.0, 50.0),
            " m",
            Some(0.0),
        );
        w::triple(ui, c, "Turn in degrees", &mut e.turn, 0.5, -360.0);
        e.turn = e.turn.map(|t| t.min(360.0));
        w::switch(
            ui,
            c,
            "Belongs to something that flies",
            "Only for looking at it: here and for AI tools it then flies in a circle",
            &mut e.flies,
        );
    });
}

/// The settings of an object for the effect that plays at it.
pub(super) fn object_effect(ui: &mut Ui, c: &Palette, doc: &Doc, o: &mut Object) -> bool {
    let all: Vec<(String, String)> = std::iter::once(("None".to_string(), String::new()))
        .chain(doc.effects.names().into_iter().map(|n| {
            let about = doc
                .effects
                .get(&n)
                .map_or(String::new(), |e| e.about.clone());
            (n, about)
        }))
        .collect();
    if let Some(i) = w::list(
        ui,
        c,
        "Effect",
        "Fire, smoke, magic and more that plays here",
        o.effect.as_deref().unwrap_or("None"),
        &all,
    ) {
        o.effect = (i > 0).then(|| all[i].0.clone());
    }
    if o.effect.is_none() {
        return false;
    }
    w::slider_to(
        ui,
        c,
        "Effect size",
        "1 is the size it was made in",
        &mut o.effect_size,
        (0.1, 4.0),
        (0.05, 50.0),
        "",
        Some(1.0),
    );
    w::slider_to(
        ui,
        c,
        "Effect height",
        "Metres above the middle of the object",
        &mut o.effect_up,
        (-3.0, 5.0),
        (-50.0, 50.0),
        " m",
        Some(0.0),
    );
    w::maybe(
        ui,
        c,
        "Effect colour",
        "Changes its hue",
        &mut o.effect_color,
        crate::scene::Rgb::hex(0xffffff),
    );
    w::wide(ui, c, "Change this effect", Some(icon::SPARK), Kind::Plain)
}

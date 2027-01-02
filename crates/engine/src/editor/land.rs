//! The page for the land: brushes that shape and paint it, roads, planting, and whole landscapes at once.

use super::view::Lens;
use super::widgets::{self as w, Kind, Palette, icon, look, plain, spoken};
use super::{Action, Editor, Facts, history};
use crate::doc::Doc;
use crate::land::{Brush, LAYERS, Land, Plan, SHAPES, Work};
use crate::scene::{Material, Rgb};
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, ScrollArea, Sense,
    Stroke, Ui, Vec2, pos2, vec2,
};
use glam::Vec3;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hand {
    Brush(Work),
    Road,
    Plant,
}

const HANDS: [(Hand, &str, &str, &str); 9] = [
    (Hand::Brush(Work::Raise), "Raise", "1", icon::RAISE),
    (Hand::Brush(Work::Lower), "Lower", "2", icon::LOWER),
    (Hand::Brush(Work::Smooth), "Smooth", "3", icon::SMOOTH),
    (Hand::Brush(Work::Flatten), "Flatten", "4", icon::LEVEL),
    (Hand::Brush(Work::Roughen), "Roughen", "5", icon::ROUGH),
    (
        Hand::Brush(Work::Erode),
        "Rain that wears it down",
        "6",
        icon::RAIN,
    ),
    (Hand::Brush(Work::Paint), "Paint", "7", icon::BRUSH),
    (Hand::Road, "Road", "8", icon::ROAD),
    (Hand::Plant, "Plant", "9", icon::PLANT),
];
const KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// What can be planted: the block, and how many metres it wants around it.
const PLANTS: [(&str, f32); 21] = [
    ("oak-tree", 7.0),
    ("pine-tree", 5.0),
    ("birch-tree", 5.0),
    ("leafy-tree", 7.0),
    ("cherry-tree", 7.0),
    ("palm-tree", 6.0),
    ("dead-tree", 6.0),
    ("gold-tree", 7.0),
    ("bush", 2.5),
    ("leafy-bush", 2.5),
    ("fern", 1.5),
    ("flowers", 1.5),
    ("reeds", 1.5),
    ("dry-grass", 1.5),
    ("mushrooms", 1.5),
    ("cactus", 5.0),
    ("rock", 5.0),
    ("cliff", 14.0),
    ("stump", 4.0),
    ("log", 4.0),
    ("crystals", 5.0),
];
/// More objects than this make a scene slow to work with.
const MANY: usize = 20_000;

/// While the mouse button is down.
struct Running {
    last: glam::Vec2,
    /// For flattening, the height where it began.
    level: f32,
    seed: u32,
    /// For roads, where it has been.
    way: Vec<glam::Vec2>,
}

pub struct Page {
    hand: Hand,
    radius: f32,
    soft: f32,
    strength: f32,
    /// Flatten to this height instead of that under the brush.
    level: Option<f32>,
    layer: usize,
    road_width: f32,
    road_layer: usize,
    plants: Vec<&'static str>,
    apart: f32,
    /// How different the sizes are, from 0 to 1.
    mixed: f32,
    only_grass: bool,
    stroke: Option<Running>,
    plan: Plan,
    size: f32,
    /// A whole new land is worked out on another thread.
    making: Option<Receiver<Result<Land, String>>>,
    pictures: HashMap<&'static str, egui::TextureHandle>,
    /// Another number for every stroke, so that no two are the same.
    count: u32,
    bare: bool,
    /// The scene whose land was seen from above once.
    seen: Option<String>,
}

#[cfg(test)]
impl Page {
    pub fn show_panels(&mut self) {
        self.bare = false;
    }
}
impl Default for Page {
    fn default() -> Self {
        Self {
            hand: Hand::Brush(Work::Raise),
            radius: 20.0,
            soft: 0.8,
            strength: 0.5,
            level: None,
            layer: 1,
            road_width: 5.0,
            road_layer: 1,
            plants: vec!["oak-tree", "bush"],
            apart: 7.0,
            mixed: 0.4,
            only_grass: true,
            stroke: None,
            plan: Plan::usual("hills"),
            size: 1024.0,
            making: None,
            pictures: HashMap::new(),
            seen: None,
            count: 0,
            bare: false,
        }
    }
}

impl Page {
    pub fn forget_pictures(&mut self) {
        self.pictures.clear();
    }

    /// What one moment of the brush does, when the button is held for `dt` seconds.
    fn brush(&self, work: Work, dt: f32, stroke: &Running) -> Brush {
        // So much of the way in one second, whatever the FPS.
        let part =
            |each_second: f32| 1.0 - (1.0 - self.strength.clamp(0.02, 0.98)).powf(dt * each_second);
        let amount = match work {
            // A wide brush makes large hills, and a small one small bumps, in about the same time.
            Work::Raise | Work::Lower => self.strength * (self.radius * 0.9).max(2.0) * dt,
            Work::Roughen => self.strength * (self.radius * 0.3).max(1.0) * dt,
            Work::Smooth | Work::Flatten => part(9.0),
            Work::Erode => part(3.0),
            Work::Paint => part(14.0),
        };
        Brush {
            work,
            radius: self.radius,
            soft: self.soft,
            amount,
            height: self.level.unwrap_or(stroke.level),
            layer: self.layer,
            seed: stroke.seed,
        }
    }
}

impl Editor {
    pub(super) fn land_keys(&mut self, ui: &Ui) {
        let hit = |k: Key| ui.ctx().input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let l = &mut self.land;
        for (k, h) in KEYS.into_iter().zip(HANDS) {
            if hit(k) {
                l.hand = h.0;
            }
        }
        for (k, by) in [(Key::OpenBracket, 0.8), (Key::CloseBracket, 1.25)] {
            if hit(k) {
                l.radius = (l.radius * by).clamp(1.0, 400.0);
            }
        }
        if hit(Key::H) {
            l.bare = !l.bare;
        }
    }

    /// The end of a stroke, also when something else came between.
    pub(super) fn lift_brush(&mut self, doc: &mut Doc) {
        let Some(s) = self.land.stroke.take() else {
            return;
        };
        if self.land.hand == Hand::Road && s.way.len() > 1 {
            let l = &self.land;
            let (wide, layer) = (l.road_width, l.road_layer);
            // Fewer points give a smoother road than every wobble of the hand.
            let mut way = vec![s.way[0]];
            for p in &s.way[1..] {
                if way
                    .last()
                    .is_some_and(|q| q.distance(*p) > (wide * 2.5).max(8.0))
                {
                    way.push(*p);
                }
            }
            let end = s.way[s.way.len() - 1];
            if way.len() > 1 && way.last().is_some_and(|q| q.distance(end) < wide) {
                way.pop();
            }
            way.push(end);
            if way[0].distance(end) > 1.0 || way.len() > 2 {
                doc.edit_land(|l| l.road(&way, wide, Some(layer)));
            }
        }
        doc.land_done();
    }

    pub(super) fn land_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        facts: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        let show = ui.ctx().animate_bool_with_time(
            ui.scope_id().with("land panels"),
            !self.land.bare,
            0.22,
        );
        let away = (1.0 - show) * 380.0;
        let right = Rect::from_min_max(
            pos2(body.right() - 344.0 + away, body.top() + 14.0),
            body.max - vec2(14.0 - away, 14.0),
        );
        let end = right.left().min(body.right()) - 14.0;
        let strip = Rect::from_min_max(
            pos2(body.left() + 14.0, body.bottom() - 154.0 + away),
            pos2(end, body.bottom() - 14.0 + away),
        );

        // Whoever still stands where the player starts sees all of it first.
        if doc.scene.land.is_some() && self.land.seen.as_ref() != Some(&doc.file) {
            self.land.seen = Some(doc.file.clone());
            if self.eye.distance(doc.scene.spawn.into()) < 12.0 {
                self.overlook(doc);
            }
        }
        self.field(ui, body, doc);
        super::scene::speed(ui, &c, body.min + Vec2::splat(14.0), facts, actions);
        if doc.scene.land.is_some() {
            let middle = (body.left() + 170.0 + end) * 0.5;
            self.hands(ui, pos2(middle, body.top() + 38.0));
        }
        if show > 0.01 {
            w::float(ui, &c, right, 24.0);
            let list = right.shrink2(vec2(12.0, 12.0));
            w::column(ui, "land settings", list, |ui| self.land_settings(ui, doc));
            self.shapes(ui, strip, doc);
        }
        self.made(doc, actions);
        let low = strip.top().min(body.bottom()) - 14.0;
        let centre = (body.left() + end) * 0.5;
        if self.land.making.is_some() {
            say(ui, pos2(centre, low - 20.0), "Making the land", true);
            ui.ctx().request_repaint();
        } else if self.flying {
            say(
                ui,
                pos2(centre, low - 20.0),
                &format!(
                    "WASD to fly, Q and E for down and up, Shift for faster, wheel for speed: {} m/s",
                    plain(self.speed, 1)
                ),
                false,
            );
        } else if doc.scene.land.is_none() {
            let r =
                Rect::from_center_size(pos2(centre, body.center().y - 60.0), vec2(430.0, 168.0));
            let p = w::float(ui, &c, r, 28.0);
            look::tile(
                &p,
                &c,
                Rect::from_center_size(r.min + vec2(46.0, 46.0), Vec2::splat(44.0)),
                icon::LAND,
                look::HOT,
            );
            look::text(
                &p,
                r.min + vec2(82.0, 46.0),
                Align2::LEFT_CENTER,
                "No land here yet",
                20.0,
                600.0,
                c.ink,
            );
            look::lines(
                &p,
                r.min + vec2(26.0, 84.0),
                Align2::LEFT_TOP,
                "Choose a shape below and the scene stands on it a moment later. Then sculpt it with brushes, lead roads through it and plant forests.",
                14.5,
                430.0,
                c.muted,
                r.width() - 52.0,
            );
        } else {
            let words = match self.land.hand {
                Hand::Road => "Pull the mouse along where the road should go",
                Hand::Plant => {
                    "Hold the mouse button to plant, with Ctrl to clear. Right button to fly"
                }
                Hand::Brush(Work::Raise | Work::Lower) => {
                    "Hold to sculpt, with Ctrl the other way round, with Shift to smooth. [ and ] change the size"
                }
                _ => {
                    "Hold to work on the land, with Shift to smooth. [ and ] change the size. Right button to fly"
                }
            };
            say(ui, pos2(centre, low - 20.0), words, false);
        }
        self.head(ui, head, doc, actions);
    }

    /// The view itself: the brush on the ground, and flying around.
    fn field(&mut self, ui: &mut Ui, body: Rect, doc: &mut Doc) {
        let r = ui.interact(body, ui.scope_id().with("field"), Sense::click_and_drag());
        let (right, down, scroll, shift, turned, dt) = ui.input(|i| {
            (
                i.pointer.secondary_pressed(),
                i.pointer.primary_down(),
                i.smooth_scroll_delta(),
                i.modifiers.shift,
                i.modifiers.command,
                i.stable_dt.min(0.1),
            )
        });
        if r.hovered() && right && self.land.stroke.is_none() {
            (self.flying, self.glide) = (true, None);
        }
        if r.hovered() {
            if shift {
                self.land.radius =
                    (self.land.radius * (1.0 + (scroll.x + scroll.y) * 0.004)).clamp(1.0, 400.0);
            } else if scroll.y != 0.0 {
                // Further away it goes in larger steps.
                let far = doc.scene.land.as_ref().map_or(8.0, |l| {
                    (self.eye.y - l.height(glam::Vec2::new(self.eye.x, self.eye.z)))
                        .abs()
                        .clamp(6.0, 400.0)
                });
                self.glide = None;
                self.eye += self.view().rot * Vec3::NEG_Z * scroll.y * 0.0025 * far;
            }
        }
        if r.dragged_by(PointerButton::Middle) {
            let d = r.drag_delta();
            self.glide = None;
            self.look(-d.x * 0.003, -d.y * 0.003);
        }
        let held = down && r.is_pointer_button_down_on() && !self.flying;
        if !held && self.land.stroke.is_some() {
            self.lift_brush(doc);
        }
        if doc.scene.land.is_none() {
            return;
        }
        let Some(mouse) = r
            .interact_pointer_pos()
            .filter(|_| held)
            .or(r.hover_pos())
            .filter(|_| !self.flying)
        else {
            return;
        };
        let lens = Lens {
            view: self.view(),
            rect: body,
        };
        let ray = lens.ray(mouse);
        let hit = doc
            .scene
            .land
            .as_ref()
            .and_then(|l| l.ray(ray.from, ray.dir, 9000.0))
            .map(|t| ray.from + ray.dir * t);
        if let Some(p) = hit {
            let at = glam::Vec2::new(p.x, p.z);
            if held {
                self.work(doc, at, p.y, shift, turned, dt);
                ui.ctx().request_repaint();
            }
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            self.ring(ui, &lens, doc, at, turned);
        }
        // The way of a road that isn't built yet.
        if let (Some(s), Some(l)) = (&self.land.stroke, &doc.scene.land)
            && self.land.hand == Hand::Road
        {
            let p = ui.painter().with_clip_rect(body);
            for q in s.way.windows(2) {
                let up = |v: glam::Vec2| Vec3::new(v.x, l.height(v) + 0.1, v.y);
                if let Some(line) = lens.line(up(q[0]), up(q[1])) {
                    p.line_segment(line, Stroke::new(9.0, Color32::from_black_alpha(70)));
                    p.line_segment(line, Stroke::new(5.0, look::ORANGE));
                }
            }
        }
    }

    /// One frame with the button down.
    fn work(
        &mut self,
        doc: &mut Doc,
        at: glam::Vec2,
        height: f32,
        shift: bool,
        turned: bool,
        dt: f32,
    ) {
        let l = &mut self.land;
        let begins = l.stroke.is_none();
        if begins {
            l.count = l.count.wrapping_add(1);
            l.stroke = Some(Running {
                last: at,
                level: height,
                seed: l.count.wrapping_mul(7919),
                way: vec![at],
            });
        }
        let Some(s) = &l.stroke else { return };
        let from = s.last;
        match l.hand {
            Hand::Brush(work) => {
                let work = match work {
                    _ if shift => Work::Smooth,
                    Work::Raise if turned => Work::Lower,
                    Work::Lower if turned => Work::Raise,
                    w => w,
                };
                let mut b = l.brush(work, dt, s);
                if work == Work::Erode {
                    b.seed = b.seed.wrapping_add((self.time * 60.0) as u32);
                }
                // A quick movement leaves no gaps, and doesn't do more than a slow one.
                let count = (from.distance(at) / (b.radius * 0.25).max(0.1))
                    .ceil()
                    .clamp(1.0, 64.0);
                if matches!(work, Work::Raise | Work::Lower | Work::Roughen) {
                    b.amount /= count;
                }
                doc.edit_land(|land| {
                    for i in 1..=count as usize {
                        land.touch(from.lerp(at, i as f32 / count), &b);
                    }
                });
            }
            Hand::Road => {
                if let Some(s) = &mut l.stroke
                    && s.way.last().is_none_or(|q| q.distance(at) > 1.0)
                {
                    s.way.push(at);
                }
            }
            Hand::Plant if begins || from.distance(at) > (l.radius * 0.3).max(0.5) => {
                self.plant(doc, at, turned)
            }
            // Stay with the last place until the brush has moved far enough.
            Hand::Plant => return,
        }
        if let Some(s) = &mut self.land.stroke {
            s.last = at;
        }
    }

    /// One touch of the brush that plants, or clears.
    fn plant(&mut self, doc: &mut Doc, at: glam::Vec2, clear: bool) {
        let l = &self.land;
        let radius = l.radius;
        let flat = |p: [f32; 3]| glam::Vec2::new(p[0], p[2]);
        if clear {
            let plant = |m: &str| {
                m.strip_prefix(crate::kit::PREFIX)
                    .and_then(|n| n.split('/').next())
                    .is_some_and(|n| PLANTS.iter().any(|p| p.0 == n))
            };
            let gone = |o: &crate::scene::Object| {
                !o.locked
                    && flat(o.position).distance(at) < radius
                    && o.model.as_deref().is_some_and(plant)
            };
            if doc.scene.objects.iter().any(gone) {
                let _ = doc.edit_all_live(|s, _| {
                    s.objects.retain(|o| !gone(o));
                    Ok(())
                });
            }
            return;
        }
        let Some(land) = doc
            .scene
            .land
            .clone()
            .filter(|_| !l.plants.is_empty() && doc.scene.objects.len() < MANY)
        else {
            return;
        };
        let mut near: Vec<(glam::Vec2, f32)> = doc
            .scene
            .objects
            .iter()
            .filter(|o| {
                flat(o.position).distance(at) < radius + 60.0 && o.size[0].max(o.size[2]) < 60.0
            })
            .map(|o| {
                // Plants may grow into each other a little, but not into a house.
                let plant = o.model.as_deref().is_some_and(|m| {
                    m.starts_with(crate::kit::PREFIX)
                        && PLANTS
                            .iter()
                            .any(|p| m[crate::kit::PREFIX.len()..].starts_with(p.0))
                });
                (
                    flat(o.position),
                    if plant {
                        0.0
                    } else {
                        o.size[0].max(o.size[2]) * 0.5
                    },
                )
            })
            .collect();
        let mut seed =
            (self.time * 1e4) as u64 ^ ((at.x * 131.0) as i64 as u64) << 20 ^ 0x9e37_79b9;
        let mut chance = || {
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
        };
        let tries = ((radius / l.apart.max(0.5)).powi(2) * 3.0)
            .ceil()
            .clamp(4.0, 400.0) as usize;
        let mut ops: Vec<Value> = vec![];
        for _ in 0..tries {
            let p = at
                + glam::Vec2::from_angle(chance() * std::f32::consts::TAU)
                    * radius
                    * chance().sqrt();
            let (name, room) = PLANTS[PLANTS
                .iter()
                .position(|x| {
                    x.0 == l.plants
                        [((chance() * l.plants.len() as f32) as usize).min(l.plants.len() - 1)]
                })
                .unwrap_or(0)];
            // Small plants stand closer together than large ones.
            let most = l
                .plants
                .iter()
                .filter_map(|n| PLANTS.iter().find(|x| x.0 == *n))
                .map(|x| x.1)
                .fold(1.0, f32::max);
            let apart = l.apart * (room / most).max(0.35);
            let stone = matches!(name, "rock" | "cliff" | "crystals");
            let good = land.covers(p)
                && (stone || land.normal(p).y > 0.8)
                && (!l.only_grass || stone || land.layer_at(p) == 0);
            if !good || near.iter().any(|(q, r)| q.distance(p) < apart.max(r + 0.5)) {
                continue;
            }
            near.push((p, 0.0));
            let scale = 1.0 + (chance() - 0.5) * l.mixed;
            ops.push(json!({ "op": "place", "block": name, "at": [p.x, p.y], "variant": (chance() * 3.0) as u32 % 3 + 1, "yaw": (chance() * 360.0 - 180.0).round(), "scale": (scale * 100.0).round() / 100.0 }));
        }
        if !ops.is_empty() && doc.load_for(&ops).is_ok() {
            let _ = doc.edit_all_live(|s, library| {
                ops.iter()
                    .try_for_each(|op| crate::doc::apply(s, op, library).map(drop))
            });
        }
    }

    /// Where the brush works, drawn on the ground.
    fn ring(&self, ui: &Ui, lens: &Lens, doc: &Doc, at: glam::Vec2, turned: bool) {
        let (l, Some(land)) = (&self.land, &doc.scene.land) else {
            return;
        };
        let p = ui.painter().with_clip_rect(lens.rect);
        let radius = if l.hand == Hand::Road {
            l.road_width * 0.5
        } else {
            l.radius
        };
        let up = |v: glam::Vec2| Vec3::new(v.x, land.height(v) + 0.05 + radius * 0.004, v.y);
        let circle = |r: f32, line: Stroke| {
            let n = 72;
            let all: Vec<Vec3> = (0..=n)
                .map(|i| {
                    up(
                        at + glam::Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU)
                            * r,
                    )
                })
                .collect();
            for q in all.windows(2) {
                if let Some(s) = lens.line(q[0], q[1]) {
                    p.line_segment(s, line);
                }
            }
        };
        let colour = match l.hand {
            Hand::Plant => look::GREEN,
            Hand::Brush(Work::Paint) => land.layers.get(l.layer).map_or(look::ORANGE, |l| {
                look::mix(shown(l.material, l.tint), Color32::WHITE, 0.25)
            }),
            _ => look::ORANGE,
        };
        let colour = if turned && l.hand == Hand::Plant {
            w::RED
        } else {
            colour
        };
        circle(radius, Stroke::new(5.0, Color32::from_black_alpha(80)));
        circle(radius, Stroke::new(2.5, colour));
        if let Hand::Brush(_) = l.hand {
            circle(
                radius * (1.0 - l.soft).max(0.04),
                Stroke::new(1.5, Color32::from_white_alpha(170)),
            );
        }
    }

    /// The tools in the middle at the top.
    fn hands(&mut self, ui: &mut Ui, at: Pos2) {
        let c = self.colours;
        let r = Rect::from_center_size(at, vec2(HANDS.len() as f32 * 42.0 + 78.0, 48.0));
        let p = w::float(ui, &c, r, 24.0);
        let mut x = r.left() + 27.0;
        for (i, (hand, name, key, path)) in HANDS.into_iter().enumerate() {
            if i == 6 {
                p.vline(x - 15.0, r.y_range().shrink(14.0), Stroke::new(1.5, c.dots));
                x += 6.0;
            }
            if w::tool(
                ui,
                &c,
                pos2(x, at.y),
                name,
                key,
                path,
                self.land.hand == hand,
            ) {
                self.land.hand = hand;
            }
            x += 42.0;
        }
        p.vline(x - 15.0, r.y_range().shrink(14.0), Stroke::new(1.5, c.dots));
        if w::tool(
            ui,
            &c,
            pos2(x + 6.0, at.y),
            if self.land.bare {
                "Show the panels"
            } else {
                "Only the land"
            },
            "H",
            icon::FRAME,
            self.land.bare,
        ) {
            self.land.bare = !self.land.bare;
        }
    }

    fn land_settings(&mut self, ui: &mut Ui, doc: &mut Doc) {
        let c = self.colours;
        if let Some(land) = doc.scene.land.clone() {
            let (name, path) = HANDS
                .iter()
                .find(|h| h.0 == self.land.hand)
                .map_or(("Brush", icon::BRUSH), |h| {
                    (if h.2 == "6" { "Rain" } else { h.1 }, h.3)
                });
            w::section(ui, &c, name, path, true, |ui| self.hand_settings(ui, &land));
            let mut new = land.clone();
            w::section(ui, &c, "Kinds of ground", icon::LOOK, true, |ui| {
                grounds(ui, &c, &mut new, &mut self.land.layer)
            });
            if new.layers != land.layers || new.steep != land.steep {
                doc.edit_land(|l| (l.layers, l.steep) = (new.layers, new.steep));
            }
        }
        let none = doc.scene.land.is_none();
        w::section(ui, &c, "The whole shape", icon::LAND, none, |ui| {
            let l = &mut self.land;
            w::about(
                ui,
                &c,
                SHAPES
                    .iter()
                    .find(|s| s.0 == l.plan.shape)
                    .map_or("", |s| s.1),
            );
            w::choice(
                ui,
                &c,
                "Size of the world",
                &mut l.size,
                &[
                    (256.0, "256 m"),
                    (512.0, "512 m"),
                    (1024.0, "1 km"),
                    (2048.0, "2 km"),
                    (4096.0, "4 km"),
                    (8192.0, "8 km"),
                ],
            );
            if l.plan.shape != "flat" {
                let usual = Plan::usual(&l.plan.shape);
                w::slider(
                    ui,
                    &c,
                    "Height",
                    "From the lowest to the highest place, about",
                    &mut l.plan.height,
                    (2.0, 600.0),
                    " m",
                    Some(usual.height),
                );
                w::slider(
                    ui,
                    &c,
                    "Width",
                    "From one rise to the next, about",
                    &mut l.plan.width,
                    (40.0, 2000.0),
                    " m",
                    Some(usual.width),
                );
                w::slider(
                    ui,
                    &c,
                    "Worn by rain",
                    "Gullies and ridges, as years of rain leave them",
                    &mut l.plan.erosion,
                    (0.0, 1.0),
                    "",
                    Some(usual.erosion),
                );
            }
            ui.add_space(4.0);
            let busy = l.making.is_some();
            if w::wide(
                ui,
                &c,
                if busy {
                    "Making it"
                } else if none {
                    "Make this land"
                } else {
                    "Make it again like this"
                },
                Some(if none { icon::LAND } else { icon::AGAIN }),
                Kind::Main,
            ) && !busy
            {
                self.make(doc);
            }
            if !none
                && w::wide(ui, &c, "Another one", Some(icon::DICE), Kind::Plain)
                && self.land.making.is_none()
            {
                self.land.plan.seed =
                    self.land.plan.seed.wrapping_mul(69_069).wrapping_add(1) % 100_000;
                self.make(doc);
            }
        });
        if doc.scene.land.is_none() {
            return;
        }
        w::section(ui, &c, "World", icon::GLOBE, true, |ui| {
            let mut far = doc.scene.load_distance;
            let mut on = far > 0.0;
            if w::switch(
                ui,
                &c,
                "Load in pieces",
                "Only what is near the player is drawn, solid and alive in the game. What is further away sleeps until somebody comes near. That keeps large worlds fast",
                &mut on,
            ) {
                far = if on { 400.0 } else { 0.0 };
            }
            if on {
                w::slider(
                    ui,
                    &c,
                    "How far",
                    "Small things disappear at half of this distance, and very large ones are seen from further away",
                    &mut far,
                    (50.0, 2000.0),
                    " m",
                    Some(400.0),
                );
            }
            if far != doc.scene.load_distance {
                let _ = doc.edit_all_live(|s, _| {
                    s.load_distance = far;
                    Ok(())
                });
            }
            let old = doc.scene.environment.clone();
            let mut e = old.clone();
            w::slider(
                ui,
                &c,
                "Growing grass",
                "Real blades of grass wherever the ground is grass. Costs some speed",
                &mut e.grass,
                (0.0, 1.0),
                "",
                Some(0.0),
            );
            if e.grass > 0.0 {
                w::slider(
                    ui,
                    &c,
                    "Its height",
                    "0.1 is a lawn, 0.9 is wild grass",
                    &mut e.grass_height,
                    (0.05, 2.0),
                    " m",
                    Some(0.4),
                );
                w::slider(
                    ui,
                    &c,
                    "Flowers in it",
                    "",
                    &mut e.flowers,
                    (0.0, 1.0),
                    "",
                    Some(0.0),
                );
            }
            if e != old {
                doc.edit_environment(e);
            }
            if let Some(l) = &doc.scene.land {
                let [low, high] = l.bounds();
                w::about(
                    ui,
                    &c,
                    &format!(
                        "{} m wide, from {} to {} m high, a point every {} m. {} objects stand in this world.",
                        plain(l.size(), 0),
                        plain(low, 0),
                        plain(high, 0),
                        plain(l.step, 2),
                        doc.scene.objects.len()
                    ),
                );
            }
            if w::wide(ui, &c, "Take the land away", Some(icon::TRASH), Kind::Plain) {
                let _ = doc.edit(|s, _| {
                    s.land = None;
                    Ok(())
                });
            }
        });
    }

    fn hand_settings(&mut self, ui: &mut Ui, land: &Land) {
        let c = self.colours;
        let l = &mut self.land;
        let largest = (land.size() * 0.25).clamp(20.0, 400.0);
        let ground = |ui: &mut Ui, layer: &mut usize| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
            let step = (r.width() + 8.0) / LAYERS as f32;
            for (i, k) in land.layers.iter().enumerate() {
                let q =
                    Rect::from_min_size(r.min + vec2(i as f32 * step, 2.0), vec2(step - 8.0, 62.0));
                let a = look::tap(ui, &format!("Ground {}", k.name), q);
                let p = ui.painter();
                let t = ui
                    .ctx()
                    .animate_bool_with_time(a.id.with("on"), *layer == i, 0.12);
                let s = Rect::from_min_size(q.min, vec2(q.width(), 42.0));
                p.rect_filled(s, look::round(12.0), shown(k.material, k.tint));
                p.rect_stroke(
                    s,
                    look::round(12.0),
                    Stroke::new(
                        1.0 + 1.5 * t,
                        look::mix(c.dots, look::ORANGE, t.max(0.5 * look::lit(ui, &a))),
                    ),
                    egui::StrokeKind::Outside,
                );
                look::text(
                    p,
                    pos2(q.center().x, q.bottom()),
                    Align2::CENTER_BOTTOM,
                    &spoken(&k.name),
                    12.5,
                    500.0,
                    if *layer == i { c.ink } else { c.muted },
                );
                if a.clicked() {
                    *layer = i;
                }
            }
        };
        match l.hand {
            Hand::Road => {
                w::slider(
                    ui,
                    &c,
                    "Width",
                    "",
                    &mut l.road_width,
                    (1.0, 30.0),
                    " m",
                    Some(5.0),
                );
                w::label(ui, &c, "Made of");
                ground(ui, &mut l.road_layer);
                w::about(
                    ui,
                    &c,
                    "It is level from side to side and takes the bumps out of the way, but follows the hills.",
                );
            }
            Hand::Plant => {
                w::slider(
                    ui,
                    &c,
                    "Size",
                    "Keys [ and ]",
                    &mut l.radius,
                    (1.0, largest),
                    " m",
                    Some(20.0),
                );
                w::slider(
                    ui,
                    &c,
                    "Apart",
                    "Metres between the large ones. Small plants stand closer",
                    &mut l.apart,
                    (1.0, 40.0),
                    " m",
                    Some(7.0),
                );
                w::slider(
                    ui,
                    &c,
                    "Mixed sizes",
                    "",
                    &mut l.mixed,
                    (0.0, 1.0),
                    "",
                    Some(0.4),
                );
                w::switch(
                    ui,
                    &c,
                    "Only on grass",
                    "Roads, rock, sand and snow stay free. Stones stand everywhere",
                    &mut l.only_grass,
                );
                w::label(ui, &c, "What grows. Choose several for a mixed forest");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                    for (name, room) in PLANTS {
                        let on = l.plants.contains(&name);
                        if super::scene::chip(ui, &c, &spoken(name), on) {
                            if on {
                                l.plants.retain(|p| *p != name);
                            } else {
                                l.plants.push(name);
                            }
                            l.apart = PLANTS
                                .iter()
                                .filter(|p| l.plants.contains(&p.0))
                                .map(|p| p.1)
                                .fold(0.0, f32::max)
                                .max(if on { 1.0 } else { room });
                        }
                    }
                });
            }
            Hand::Brush(work) => {
                w::slider(
                    ui,
                    &c,
                    "Size",
                    "Keys [ and ], or Shift with the wheel",
                    &mut l.radius,
                    (1.0, largest),
                    " m",
                    Some(20.0),
                );
                w::slider(
                    ui,
                    &c,
                    "Strength",
                    "",
                    &mut l.strength,
                    (0.05, 1.0),
                    "",
                    Some(0.5),
                );
                w::slider(
                    ui,
                    &c,
                    "Softness",
                    "How much of the brush fades out. 0 has a hard edge",
                    &mut l.soft,
                    (0.0, 1.0),
                    "",
                    Some(0.8),
                );
                if work == Work::Flatten {
                    let mut set = l.level.is_some();
                    if w::switch(
                        ui,
                        &c,
                        "To a set height",
                        "Otherwise to the height at which you begin",
                        &mut set,
                    ) {
                        l.level = set.then_some(0.0);
                    }
                    if let Some(h) = &mut l.level {
                        w::amount(ui, &c, "Height", "", h, 0.1, (-500.0, 1000.0), " m");
                    }
                }
                if work == Work::Paint {
                    w::label(ui, &c, "Paint with");
                    ground(ui, &mut l.layer);
                }
            }
        }
    }

    /// Whole landscapes to choose from.
    fn shapes(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let place = r.shrink(12.0);
        let mut chosen = None;
        // One picture in a frame, so that the page opens at once.
        if let Some((name, _)) = SHAPES
            .iter()
            .find(|s| !self.land.pictures.contains_key(s.0))
        {
            let t = ui.ctx().load_texture(
                format!("land {name}"),
                miniature(name),
                egui::TextureOptions::LINEAR,
            );
            self.land.pictures.insert(name, t);
            ui.ctx().request_repaint();
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            if ui.rect_contains_pointer(place) {
                ui.input_mut(|i| {
                    if i.smooth_scroll_delta.x == 0.0 {
                        i.smooth_scroll_delta = vec2(i.smooth_scroll_delta.y, 0.0);
                    }
                });
            }
            ScrollArea::horizontal()
                .id_salt("shapes")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let step = (place.width() + 10.0) / SHAPES.len() as f32;
                    let step = step.clamp(112.0, 190.0);
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(SHAPES.len() as f32 * step - 10.0, place.height() - 4.0),
                        Sense::hover(),
                    );
                    for (i, (name, about)) in SHAPES.iter().enumerate() {
                        let q = Rect::from_min_size(
                            whole.min + vec2(i as f32 * step, 0.0),
                            vec2(step - 10.0, whole.height()),
                        );
                        let t = self
                            .land
                            .pictures
                            .get(name)
                            .map(|t| (t.id(), t.resolution_vec2()));
                        let on = doc.scene.land.is_some() && self.land.plan.shape == *name;
                        if w::card(ui, &c, q, &spoken(name), t, icon::LAND, on, Sense::click())
                            .on_hover_text(*about)
                            .clicked()
                        {
                            chosen = Some(*name);
                        }
                    }
                });
        });
        if let Some(name) = chosen
            && self.land.making.is_none()
        {
            self.land.plan = Plan {
                seed: self.land.plan.seed,
                ..Plan::usual(name)
            };
            self.make(doc);
        }
    }

    /// Begin to work out a new land. It is put in by `made` when it is ready.
    fn make(&mut self, doc: &Doc) {
        let (plan, size, old) = (
            self.land.plan.clone(),
            self.land.size,
            doc.scene.land.clone(),
        );
        let (send, get) = channel();
        self.land.making = Some(get);
        std::thread::spawn(move || {
            let op = json!({ "do": "make", "shape": plan.shape, "size": size, "height": plan.height, "width": plan.width, "erosion": plan.erosion, "seed": plan.seed });
            let mut scene = crate::scene::Scene {
                land: old,
                ..Default::default()
            };
            let done = crate::land::change(&mut scene, &op)
                .and_then(|_| scene.land.ok_or("no land was made".into()));
            let _ = send.send(done);
        });
    }

    #[cfg(test)]
    pub fn land_page_make(&mut self, doc: &Doc) {
        self.make(doc);
    }

    fn made(&mut self, doc: &mut Doc, actions: &mut Vec<Action>) {
        let Some(get) = &self.land.making else { return };
        let done = match get.try_recv() {
            Ok(d) => d,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("something went wrong".into()),
        };
        self.land.making = None;
        // A stroke that is still going on belongs to the old land.
        self.lift_brush(doc);
        let first = doc
            .scene
            .land
            .as_ref()
            .is_none_or(|l| done.as_ref().is_ok_and(|n| n.size() != l.size()));
        let done = done.and_then(|new| {
            doc.commit();
            doc.edit(|s, _| {
                let old = s.land.replace(new);
                crate::land::follow(s, old.as_ref());
                // Large worlds are fast from the beginning this way.
                if s.load_distance == 0.0 && s.land.as_ref().is_some_and(|l| l.size() > 1000.0) {
                    s.load_distance = 600.0;
                }
                Ok(())
            })
        });
        match done {
            Ok(()) if first => self.overlook(doc),
            Ok(()) => {}
            Err(e) => actions.push(Action::Note(format!("The land could not be made: {e}"))),
        }
    }

    /// Glide to where the land can be seen well, above the place where the player starts.
    fn overlook(&mut self, doc: &Doc) {
        let Some(l) = &doc.scene.land else { return };
        let s = doc.scene.spawn;
        let far = (l.size() * 0.16).clamp(40.0, 260.0);
        let at = glam::Vec2::new(s[0], s[2]);
        let eye = at + glam::Vec2::new(0.35, 1.0).normalize() * far;
        // Above everything in between.
        let top = (0..=20)
            .map(|i| l.height(at.lerp(eye, i as f32 / 20.0)))
            .fold(f32::MIN, f32::max);
        let eye = Vec3::new(eye.x, top + far * 0.3, eye.y);
        let d = Vec3::new(at.x, l.height(at) + far * 0.08, at.y) - eye;
        let (yaw, pitch) = ((-d.x).atan2(-d.z), d.normalize().y.asin());
        self.speed = self.speed.max(25.0);
        self.glide_to(
            eye,
            glam::Quat::from_rotation_y(yaw) * glam::Quat::from_rotation_x(pitch),
        );
    }
}

/// The layers with their colours and materials.
fn grounds(ui: &mut Ui, c: &Palette, land: &mut Land, chosen: &mut usize) {
    let all: Vec<(usize, String)> = land
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| (i, spoken(&l.name)))
        .collect();
    let names: Vec<(usize, &str)> = all.iter().map(|(i, n)| (*i, n.as_str())).collect();
    w::choice(ui, c, "", chosen, &names);
    if let Some(l) = land.layers.get_mut(*chosen) {
        w::maybe(
            ui,
            c,
            "Colour",
            "Without one, it has the colour of its material",
            &mut l.tint,
            Rgb::hex(0x8a9a5a),
        );
        let kinds: Vec<(String, String)> = Material::ALL
            .into_iter()
            .map(|m| (m.label().to_string(), String::new()))
            .collect();
        if let Some(i) = w::list(ui, c, "Material", "", l.material.label(), &kinds) {
            l.material = Material::ALL[i];
        }
    }
    w::slider(
        ui,
        c,
        "Rock from",
        "On ground that is steeper than this, the rock shows by itself. 90 never does",
        &mut land.steep,
        (10.0, 90.0),
        "°",
        Some(38.0),
    );
}

/// About what a kind of ground looks like, for its swatch.
fn shown(m: Material, tint: Option<Rgb>) -> Color32 {
    tint.map_or(
        if m == Material::Grass {
            Color32::from_rgb(0x6f, 0x8f, 0x3e)
        } else {
            Color32::from_gray(0x8c)
        },
        w::paint,
    )
}

/// A line of help in the middle at the bottom.
fn say(ui: &Ui, at: Pos2, words: &str, busy: bool) {
    let p = ui.painter();
    let g = look::galley(p, words, 14.0, 500.0, Color32::WHITE, f32::INFINITY);
    let more = if busy { 26.0 } else { 0.0 };
    let r = Rect::from_center_size(at, g.size() + vec2(36.0 + more, 18.0));
    p.rect_filled(r, look::round(20.0), Color32::from_black_alpha(190));
    p.galley(
        pos2(r.left() + 18.0 + more, r.center().y - g.size().y * 0.5),
        g,
        Color32::WHITE,
    );
    if busy {
        let t = ui.input(|i| i.time) as f32 * 5.0;
        let m = pos2(r.left() + 27.0, r.center().y);
        for i in 0..8 {
            let a = t + i as f32 * 0.5;
            p.circle_filled(
                m + Vec2::angled(a) * 8.0,
                1.0 + i as f32 * 0.16,
                look::ORANGE.gamma_multiply(0.2 + i as f32 * 0.1),
            );
        }
    }
}

/// A small model of a landscape, seen from the side and above, painted from the real thing.
fn miniature(shape: &str) -> egui::ColorImage {
    const N: usize = 200;
    const TALL: usize = 132;
    let mut plan = Plan::usual(shape);
    // A few rises fit into the picture, whatever their real size.
    let step = match shape {
        "dunes" => 2.6,
        "plains" => 5.0,
        "flat" => 4.0,
        _ => 5.5,
    };
    plan.seed = 3;
    let mut px = vec![Color32::TRANSPARENT; N * TALL];
    let sky = |y: usize| {
        look::mix(
            Color32::from_rgb(0x8f, 0xb4, 0xdc),
            Color32::from_rgb(0xf1, 0xe6, 0xd4),
            y as f32 / 60.0,
        )
    };
    for (i, p) in px.iter_mut().enumerate() {
        *p = sky(i / N);
    }
    let Ok((rough, paint)) = crate::land::make(N, step, &plan) else {
        return egui::ColorImage::new([N, TALL], px);
    };
    // A picture this small can't show every stone.
    let mut h = rough;
    for _ in 0..2 {
        let old = h.clone();
        let at = |x: usize, z: usize| old[z.min(N - 1) * N + x.min(N - 1)];
        for (i, v) in h.iter_mut().enumerate() {
            let (x, z) = (i % N, i / N);
            *v = (z.saturating_sub(1)..=z + 1)
                .flat_map(|z| (x.saturating_sub(1)..=x + 1).map(move |x| (x, z)))
                .map(|(x, z)| at(x, z))
                .sum::<f32>()
                / ((z.min(1) + 2) * (x.min(1) + 2)) as f32;
        }
    }
    let (low, high) = h
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let up = if high > low {
        (46.0 / (high - low)).min(2.4 / step)
    } else {
        0.0
    };
    let layers = Land::default().layers;
    let colour = |i: usize| {
        layers.get(i).map_or(Vec3::splat(0.5), |l| {
            let k = shown(l.material, l.tint);
            Vec3::new(k.r() as f32, k.g() as f32, k.b() as f32) / 255.0
        })
    };
    let sun = Vec3::new(-0.62, 0.55, -0.35).normalize();
    for z in 0..N {
        // From the back to the front, each row in front of the one before.
        let base = 44.0 + z as f32 * 0.75;
        for x in 0..N {
            let at = |x: usize, z: usize| h[z.min(N - 1) * N + x.min(N - 1)];
            let n = Vec3::new(
                at(x.max(2) - 2, z) - at(x + 2, z),
                step * 4.0,
                at(x, z.max(2) - 2) - at(x, z + 2),
            )
            .normalize();
            let m = paint[z * N + x].map(|v| v as f32 / 255.0);
            let mut k = colour(0) * (1.0 - m.iter().sum::<f32>()).max(0.0)
                + (0..4).map(|i| colour(i + 1) * m[i]).sum::<Vec3>();
            if shape != "dunes" {
                k = k.lerp(colour(2), ((0.82 - n.y) / 0.1).clamp(0.0, 1.0));
            }
            let far = 1.0 - z as f32 / N as f32;
            let k = (k * (0.42 + 0.85 * n.dot(sun).max(0.0)))
                .lerp(Vec3::new(0.78, 0.82, 0.86), far * 0.45)
                .clamp(Vec3::ZERO, Vec3::ONE)
                * 255.0;
            let k = Color32::from_rgb(k.x as u8, k.y as u8, k.z as u8);
            let top = (base - (at(x, z) - low) * up).max(0.0) as usize;
            for y in top..((base + 2.0) as usize).min(TALL) {
                px[y * N + x] = k;
            }
        }
    }
    egui::ColorImage::new([N, TALL], px)
}

//! A long shelf of cards with pictures, for thousands of things: NVIDIA's assets, and everything inside a game that is being brought in.
//! Only the rows that are seen are asked for, and only their pictures are read.

use super::widgets::{self as w, Palette, Texture, look};
use egui::{Align2, Color32, ColorImage, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use std::collections::HashMap;

/// As many pictures stay on the graphics card. Thousands would fill it.
const KEEP: usize = 400;

/// Small pictures on the graphics card, and when each was last seen.
#[derive(Default)]
pub struct Pictures {
    all: HashMap<usize, (egui::TextureHandle, f64)>,
}

impl Pictures {
    /// The picture of a thing. `read` is only asked while there is none yet, and gives nothing as long as it is on its way.
    pub fn get(&mut self, ui: &Ui, i: usize, now: f64, read: impl FnOnce() -> Option<ColorImage>) -> Option<Texture> {
        if let Some((t, seen)) = self.all.get_mut(&i) {
            *seen = now;
            return Some((t.id(), t.resolution_vec2()));
        }
        let t = ui.ctx().load_texture(format!("shelf {i}"), read()?, egui::TextureOptions::LINEAR);
        if self.all.len() > KEEP {
            self.all.retain(|_, s| now - s.1 < 2.0);
        }
        let out = (t.id(), t.resolution_vec2());
        self.all.insert(i, (t, now));
        Some(out)
    }
    /// Another list has other things under the same numbers.
    #[allow(dead_code)] // The page for Unreal games needs it.
    pub fn clear(&mut self) {
        self.all.clear();
    }
}

/// One thing on the shelf.
pub struct Card {
    pub title: String,
    /// What is said when the mouse rests on it.
    pub about: String,
    /// The icon as long as there is no picture.
    pub icon: &'static str,
    pub chosen: bool,
    /// Whether it is among those to take along. Without it there is no place for a tick.
    pub ticked: Option<bool>,
}

/// What the person did on the shelf.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Did {
    Choose(usize),
    Tick(usize),
}

/// How many cards stand beside each other, how wide each is, and which of `count` are between two heights.
fn rows(room: f32, count: usize, from: f32, to: f32) -> (usize, f32, std::ops::Range<usize>) {
    let n = (room / 118.0).floor().max(2.0);
    let side = (room - (n - 1.0) * 10.0) / n;
    let tall = side + 34.0;
    let (first, last) = ((from / tall).floor().max(0.0) as usize * n as usize, (to / tall).ceil().max(0.0) as usize * n as usize);
    (n as usize, side, first.min(count)..last.min(count))
}

/// The things `found`, by their numbers. `salt` is another one for every search, so that each starts at its top.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut Ui, c: &Palette, place: Rect, salt: impl std::hash::Hash + std::fmt::Debug, found: &[usize], empty: &str, mut card: impl FnMut(usize) -> Card, mut picture: impl FnMut(&Ui, usize) -> Option<Texture>) -> Option<Did> {
    let mut did = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
        w::calm_style(ui);
        ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
            let room = ui.available_width() - 8.0;
            let (n, side, _) = rows(room, 0, 0.0, 0.0);
            let step = vec2(side + 10.0, side + 34.0);
            let (whole, _) = ui.allocate_exact_size(vec2(room, found.len().div_ceil(n).max(1) as f32 * step.y), Sense::hover());
            let seen = ui.clip_rect();
            for k in rows(room, found.len(), seen.top() - whole.top(), seen.bottom() - whole.top()).2 {
                let i = found[k];
                let q = Rect::from_min_size(whole.min + vec2((k % n) as f32 * step.x, (k / n) as f32 * step.y), vec2(side, side + 24.0));
                let (x, t) = (card(i), picture(ui, i));
                let a = ui.push_id(i, |ui| w::card(ui, c, q, &x.title, t, x.icon, x.chosen, Sense::click())).inner;
                let over = a.hovered();
                if a.on_hover_text(&x.about).clicked() {
                    did = Some(Did::Choose(i));
                }
                if let Some(on) = x.ticked {
                    let r = Rect::from_center_size(pos2(q.right() - 17.0, q.top() + 17.0), vec2(28.0, 28.0));
                    let a = ui.interact(r, ui.scope_id().with(("tick", i)), Sense::click());
                    a.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Take {} along", x.title)));
                    if on || over || a.hovered() || a.has_focus() {
                        let p = ui.painter();
                        p.circle_filled(r.center(), 11.0, if on { look::ORANGE } else { Color32::from_black_alpha(120) });
                        look::icon(p, look::icon::CHECK, r.center(), 14.0, 2.2, Color32::WHITE);
                        look::focus(p, &a, r, 14.0);
                    }
                    if a.clicked() {
                        did = Some(Did::Tick(i));
                    }
                }
            }
            if found.is_empty() {
                look::text(ui.painter(), whole.left_top() + vec2(4.0, 20.0), Align2::LEFT_CENTER, empty, 14.5, 450.0, c.muted);
            }
        });
    });
    did
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_seen_is_asked_for() {
        let (n, side, all) = rows(366.0, 6240, 0.0, 500.0);
        assert_eq!((n, all.start), (3, 0));
        assert!(all.end < 20, "{all:?}");
        let (_, _, later) = rows(366.0, 6240, 100.0 * (side + 34.0), 100.0 * (side + 34.0) + 10.0);
        assert_eq!(later, 300..303);
        assert!(rows(366.0, 2, 9000.0, 9500.0).2.is_empty());
    }

    #[test]
    fn a_tick_is_not_a_choice() {
        let ctx = egui::Context::default();
        let c = look::LIGHT;
        let mut frame = |events: Vec<egui::Event>| {
            let mut did = None;
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                did = show(ui, &c, screen, "test", &[7, 8], "", |i| Card { title: i.to_string(), about: String::new(), icon: look::icon::CHECK, chosen: false, ticked: Some(false) }, |_, _| None);
            });
            out.textures_delta.clear();
            did
        };
        frame(vec![]);
        let (_, side, _) = rows(392.0, 2, 0.0, 1.0);
        for (at, wanted) in [(pos2(side - 17.0, 17.0), Did::Tick(7)), (pos2(side * 0.5, side * 0.6), Did::Choose(7))] {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(vec![egui::Event::PointerMoved(at)]);
            frame(vec![press(true)]);
            assert_eq!(frame(vec![press(false)]), Some(wanted));
        }
    }
}

//! What a screen can be made of, its layers, and all screens of the project.

use super::super::widgets::{self as w, icon, look};
use super::super::{Editor, Facts};
use super::{Go, PARTS, kind_icon, small_words};
use crate::doc::Doc;
use crate::menu::{self, Anchor, Kind, Screen, run};
use egui::{
    Align2, Color32, CursorIcon, Order, Painter, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};
use std::sync::Arc;

impl Editor {
    pub(super) fn palette_and_layers(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let p = ui.painter().clone();
        look::text(
            &p,
            r.min + vec2(18.0, 16.0),
            Align2::LEFT_TOP,
            "Add",
            17.0,
            600.0,
            c.ink,
        );
        let wide = (r.width() - 24.0) / 4.0;
        for (i, (name, path, _)) in PARTS.iter().enumerate() {
            let q = Rect::from_min_size(
                r.min + vec2(12.0 + (i % 4) as f32 * wide, 46.0 + (i / 4) as f32 * 58.0),
                vec2(wide - 4.0, 54.0),
            );
            let a = ui.interact(q, ui.scope_id().with(("part", i)), Sense::click_and_drag());
            a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
            p.rect_filled(
                q,
                look::round(14.0),
                look::hover(&c, c.fill, look::lit(ui, &a)),
            );
            look::icon(
                &p,
                path,
                pos2(q.center().x, q.top() + 20.0),
                19.0,
                1.7,
                c.ink,
            );
            small_words(&p, pos2(q.center().x, q.bottom() - 12.0), name, c.muted);
            look::focus(&p, &a, q, 14.0);
            if a.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if a.clicked() {
                self.menus.trying = None;
                self.put_part(doc, i, None);
            } else if a.drag_started() {
                (self.menus.trying, self.menus.adding) = (None, Some(i));
            }
            a.on_hover_text(format!(
                "{name}: click to put it in the middle, or pull it onto the screen"
            ));
        }
        let y = r.top() + 46.0 + PARTS.len().div_ceil(4) as f32 * 58.0 + 12.0;
        look::text(
            &p,
            pos2(r.left() + 18.0, y),
            Align2::LEFT_TOP,
            "Layers",
            17.0,
            600.0,
            c.ink,
        );
        look::text(
            &p,
            pos2(r.right() - 16.0, y + 4.0),
            Align2::RIGHT_TOP,
            "front is below",
            12.0,
            400.0,
            c.muted,
        );
        let list = Rect::from_min_max(pos2(r.left() + 10.0, y + 28.0), r.max - Vec2::splat(10.0));
        w::column(ui, "layers", list, |ui| self.layers(ui, doc));
    }

    /// Every part as a line, with what lies in it below.
    fn layers(&mut self, ui: &mut Ui, doc: &mut Doc) {
        let c = self.colours;
        ui.spacing_mut().item_spacing.y = 2.0;
        let s = doc.menu_desk.sheet.clone();
        if s.elements.is_empty() {
            return w::about(
                ui,
                &c,
                "Nothing is here yet. Pull something from above onto the screen, or ask your AI for a whole menu.",
            );
        }
        let mut order = vec![];
        rows(&s, "", 0, &mut order);
        let (mut hide, mut lock, mut drop_at) = (None, None, None);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        for (i, depth) in order {
            let e = &s.elements[i];
            let on = self.menus.chosen.contains(&e.id);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let eye =
                Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), Vec2::splat(24.0));
            let key = eye.translate(vec2(-24.0, 0.0));
            let a = ui.interact(
                Rect::from_min_max(r.min, pos2(key.left(), r.bottom())),
                ui.scope_id().with(("layer", &e.id)),
                Sense::click_and_drag(),
            );
            a.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Layer {}", e.id))
            });
            let p = ui.painter().clone();
            let (back, ink) = if on {
                (c.main, c.on_main)
            } else {
                (
                    c.fill.gamma_multiply(look::lit(ui, &a)),
                    if e.visible { c.ink } else { c.muted },
                )
            };
            p.rect_filled(r, look::round(9.0), back);
            let x = r.left() + 14.0 + depth as f32 * 13.0;
            look::icon(
                &p,
                kind_icon(e.kind),
                pos2(x, r.center().y),
                14.0,
                1.8,
                if on { c.on_main } else { c.muted },
            );
            look::short(
                &p,
                pos2(x + 14.0, r.center().y),
                &e.title(),
                13.5,
                if on { 600.0 } else { 450.0 },
                ink,
                key.left() - x - 16.0,
            );
            let near = ui.rect_contains_pointer(r);
            let quiet = if on { c.on_main } else { c.muted };
            if near || e.locked {
                let b = look::tap(ui, &format!("Lock {}", e.id), key);
                look::icon(
                    &p,
                    icon::LOCK,
                    key.center(),
                    13.0,
                    2.0,
                    if e.locked {
                        look::ORANGE
                    } else {
                        quiet.gamma_multiply(0.6)
                    },
                );
                if b.on_hover_text("Locked: the mouse doesn't pick it on the screen")
                    .clicked()
                {
                    lock = Some(i);
                }
            }
            if near || !e.visible {
                let b = look::tap(ui, &format!("Hide {}", e.id), eye);
                look::icon(
                    &p,
                    if e.visible { icon::EYE } else { icon::HIDDEN },
                    eye.center(),
                    14.0,
                    1.9,
                    quiet,
                );
                if b.on_hover_text("Show or hide").clicked() {
                    hide = Some(i);
                }
            }
            if a.clicked() {
                self.menus.trying = None;
                let more = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                self.pick(e.id.clone(), more);
            }
            if a.double_clicked() {
                self.menus.write = true;
            }
            if a.drag_started() {
                self.menus.moving = Some(e.id.clone());
            }
            // In its middle a panel takes something in. Otherwise it lands above or below.
            if let (Some(m), Some(at)) = (&self.menus.moving, pointer)
                && r.expand2(vec2(0.0, 1.0)).contains(at)
                && *m != e.id
                && !s.lies_in(&e.id, m)
            {
                let t = (at.y - r.top()) / r.height();
                let takes = matches!(e.kind, Kind::Box | Kind::Button);
                let place = if takes && (0.28..0.72).contains(&t) {
                    0
                } else if t < 0.5 {
                    -1
                } else {
                    1
                };
                match place {
                    0 => drop(p.rect_stroke(
                        r,
                        look::round(9.0),
                        Stroke::new(2.0, look::ORANGE),
                        StrokeKind::Inside,
                    )),
                    _ => drop(p.hline(
                        x - 6.0..=r.right(),
                        if place < 0 {
                            r.top() - 1.0
                        } else {
                            r.bottom() + 1.0
                        },
                        Stroke::new(2.5, look::ORANGE),
                    )),
                }
                drop_at = Some((e.id.clone(), place));
            }
        }
        if let Some(i) = hide {
            self.change(doc, |s| s.elements[i].visible ^= true);
        }
        if let Some(i) = lock {
            self.change(doc, |s| s.elements[i].locked ^= true);
        }
        if let Some(m) = &self.menus.moving {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            if !ui.input(|i| i.pointer.any_down()) {
                let m = m.clone();
                self.menus.moving = None;
                if let Some((to, place)) = drop_at {
                    self.change(doc, |s| lay(s, &m, &to, place));
                    doc.menu_desk.commit();
                }
            }
        }
    }

    pub(super) fn pick(&mut self, id: String, more: bool) {
        let all = &mut self.menus.chosen;
        if !more {
            *all = vec![id];
        } else if let Some(i) = all.iter().position(|c| *c == id) {
            all.remove(i);
        } else {
            all.push(id);
        }
    }

    /// All screens as small live pictures.
    pub(super) fn screens(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        if self.time - self.menus.read > 4.0 {
            let (folder, mine) = (doc.menus(), menu::own(&doc.menus()));
            let all = mine.iter().cloned().map(|n| (n, true)).chain(
                menu::READY
                    .iter()
                    .filter(|r| !mine.iter().any(|m| m == r.name))
                    .map(|r| (r.name.to_string(), false)),
            );
            self.menus.shelf = all
                .filter_map(|(n, own)| menu::load(&folder, &n).ok().map(|s| (n, own, Arc::new(s))))
                .collect();
            self.menus.read = self.time;
        }
        let place = r.shrink2(vec2(12.0, 12.0));
        let (theme, root, examples) = (
            doc.scene.menus.theme.clone(),
            doc.root.clone(),
            self.menus.examples.clone(),
        );
        let mut go = None;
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
                .id_salt("screens")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let (step, high) = (152.0, place.height() - 6.0);
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(96.0 + self.menus.shelf.len() as f32 * step, high),
                        Sense::hover(),
                    );
                    let q = Rect::from_min_size(whole.min, vec2(86.0, high));
                    let a = w::card(ui, &c, q, "New", None, icon::PLUS, false, Sense::click());
                    w::menu(&c, &a, 230.0, |ui| {
                        if w::row(
                            ui,
                            &c,
                            "Menu",
                            Some("M5 4h14v16H5zM8 9h8M8 13h8"),
                            "",
                            "Takes the mouse and keys, such as a title screen or a shop",
                            false,
                        ) {
                            go = Some(Go::New { menu: true });
                        }
                        if w::row(
                            ui,
                            &c,
                            "Display",
                            Some("M3 5h18v14H3zM6 8h6M15 16h3"),
                            "",
                            "Lies over the game while it goes on, such as a health bar",
                            false,
                        ) {
                            go = Some(Go::New { menu: false });
                        }
                    });
                    for (i, (name, own, s)) in self.menus.shelf.iter().enumerate() {
                        let q = Rect::from_min_size(
                            whole.min + vec2(96.0 + i as f32 * step, 0.0),
                            vec2(142.0, high),
                        );
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let now = *name == doc.menu_desk.name;
                        let s = if now { &doc.menu_desk.sheet } else { s };
                        let a = w::card(ui, &c, q, &w::spoken(name), None, "", now, Sense::click());
                        let inside = Rect::from_min_max(q.min, q.max - vec2(0.0, 24.0)).shrink(3.0);
                        preview(ui.painter(), &c, inside, s, &theme, &root, &examples);
                        if *own {
                            ui.painter().circle(
                                inside.right_top() + vec2(-8.0, 8.0),
                                4.0,
                                look::ORANGE,
                                Stroke::new(1.5, Color32::WHITE),
                            );
                        }
                        let about = if s.about.is_empty() {
                            w::spoken(name)
                        } else {
                            s.about.clone()
                        };
                        if a.on_hover_text(if *own {
                            format!("{about}\nYours")
                        } else {
                            about
                        })
                        .clicked()
                            && !now
                        {
                            go = Some(Go::Open(name.clone()));
                        }
                    }
                });
        });
        if go.is_some() {
            self.menus.wish = go;
        }
    }

    /// Something on its way from the palette to the screen.
    pub(super) fn pulled_out(&mut self, ui: &mut Ui, doc: &mut Doc) {
        let Some(which) = self.menus.adding else {
            return;
        };
        let c = self.colours;
        let Some(at) = ui.input(|i| i.pointer.interact_pos()) else {
            return self.menus.adding = None;
        };
        let target = self.menus.area.contains(at).then(|| self.landing(doc, at));
        let p = ui.ctx().layer_painter(egui::LayerId::new(
            Order::Tooltip,
            ui.scope_id().with("pulled"),
        ));
        if let Some((_, room, _)) = &target {
            p.rect_stroke(
                *room,
                look::round(6.0),
                Stroke::new(2.0, look::ORANGE),
                StrokeKind::Inside,
            );
        }
        let q = Rect::from_center_size(at, vec2(62.0, 54.0));
        look::shadow(&p, &c, q, 14.0, 6, 24, 0.3);
        p.rect_filled(q, look::round(14.0), c.panel);
        look::icon(
            &p,
            PARTS[which].1,
            pos2(at.x, q.top() + 20.0),
            19.0,
            1.7,
            c.ink,
        );
        small_words(&p, pos2(at.x, q.bottom() - 12.0), PARTS[which].0, c.muted);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if !ui.input(|i| i.pointer.any_down()) {
            self.menus.adding = None;
            if let Some((parent, _, place)) = target {
                self.put_part(doc, which, Some((parent, place.0, place.1)));
            }
        }
    }

    /// Where something that is let go here would lie: in what, where that is, and how it holds on.
    fn landing(&self, doc: &Doc, at: egui::Pos2) -> (String, Rect, (Anchor, Vec2)) {
        let s = &doc.menu_desk.sheet;
        let area = self.menus.area;
        let into = self.menus.placed.iter().rev().find(|q| {
            let e = &s.elements[q.e];
            e.kind == Kind::Box
                && e.each.is_empty()
                && !e.locked
                && !q.key.contains('#')
                && run::on_screen(area, q.rect).contains(at)
        });
        let (parent, room) = into.map_or((String::new(), area), |q| {
            (s.elements[q.e].id.clone(), run::on_screen(area, q.rect))
        });
        let scale = menu::layout::field(area.size()).1;
        // It holds on to the side that it is closest to.
        let t = (at - room.min) / room.size();
        let side = |t: f32| {
            if t < 0.34 {
                -1
            } else if t > 0.66 {
                1
            } else {
                0
            }
        };
        let (sx, sy) = (side(t.x), side(t.y));
        let off = |s: i8, at: f32, from: f32, to: f32| match s {
            -1 => (at - from) / scale,
            0 => (at - (from + to) * 0.5) / scale,
            _ => (to - at) / scale,
        };
        (
            parent,
            room,
            (
                Anchor::from_sides(sx, sy),
                vec2(
                    off(sx, at.x, room.left(), room.right()),
                    off(sy, at.y, room.top(), room.bottom()),
                ),
            ),
        )
    }

    /// The picture of the scene, cut to fill a place.
    pub(super) fn scene_in(&self, p: &Painter, r: Rect, facts: &Facts) {
        match self
            .picture
            .filter(|_| facts.ready && self.view.is_positive())
        {
            Some(t) => {
                let (a, b) = (self.view.aspect_ratio(), r.aspect_ratio());
                let part = if b > a {
                    vec2(1.0, a / b)
                } else {
                    vec2(b / a, 1.0)
                };
                p.image(
                    t,
                    r,
                    Rect::from_center_size(pos2(0.5, 0.5), part),
                    Color32::WHITE,
                );
            }
            None => hills(p, r),
        }
    }
}

/// Something behind a screen while there is no scene to see.
fn hills(p: &Painter, r: Rect) {
    let mut m = egui::Mesh::default();
    for (y, color) in [
        (r.top(), 0x2a3550),
        (r.top() + r.height() * 0.6, 0xa27a72),
        (r.bottom(), 0x1e1a20),
    ] {
        let color = Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8);
        m.colored_vertex(pos2(r.left(), y), color);
        m.colored_vertex(pos2(r.right(), y), color);
    }
    for i in [0, 2] {
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(m);
}

fn preview(
    p: &Painter,
    c: &super::Colours,
    r: Rect,
    s: &Screen,
    theme: &str,
    root: &std::path::Path,
    known: &(
        std::collections::BTreeMap<String, String>,
        menu::values::Values,
    ),
) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    hills(&p, r);
    run::still(&p, r, s, theme, root, &known.0, &known.1, &[], 1.0);
    // Round its corners with the colour around it.
    p.rect_stroke(
        r,
        look::round(12.0),
        Stroke::new(5.0, c.panel),
        StrokeKind::Outside,
    );
}

/// The parts in the order of the list, with how deep each lies.
fn rows(s: &Screen, parent: &str, depth: u32, out: &mut Vec<(usize, u32)>) {
    for (i, e) in s
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.parent == parent)
    {
        out.push((i, depth));
        rows(s, &e.id, depth + 1, out);
    }
}

/// Move a part into another one (0), or right before or behind it.
fn lay(s: &mut Screen, id: &str, to: &str, place: i32) {
    let Some(i) = s.at(id) else { return };
    let mut e = s.elements.remove(i);
    let Some(j) = s.at(to) else {
        return s.elements.insert(i, e);
    };
    let parent = if place == 0 {
        to.to_string()
    } else {
        s.elements[j].parent.clone()
    };
    if parent != e.parent {
        // Its old distance says nothing in there.
        (e.x, e.y) = (0.0, 0.0);
    }
    e.parent = parent;
    let at = if place == 0 {
        s.elements.len()
    } else {
        j + (place > 0) as usize
    };
    s.elements.insert(at, e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Element;

    #[test]
    fn layers_move_into_and_beside_each_other() {
        let one = |id: &str, parent: &str| Element {
            id: id.into(),
            parent: parent.into(),
            ..Default::default()
        };
        let mut s = Screen {
            elements: vec![one("a", ""), one("b", ""), one("c", "a"), one("d", "a")],
            ..Default::default()
        };
        lay(&mut s, "d", "c", -1);
        lay(&mut s, "b", "c", 0);
        let mut all = vec![];
        rows(&s, "", 0, &mut all);
        let all: Vec<_> = all
            .iter()
            .map(|(i, d)| (s.elements[*i].id.as_str(), *d))
            .collect();
        assert_eq!(all, [("a", 0), ("d", 1), ("c", 1), ("b", 2)]);
        s.check().unwrap();
    }
}

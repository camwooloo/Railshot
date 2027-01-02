//! Curves and rows of colours to pull into shape with the mouse.

use super::widgets::{self as w, ORANGE, Palette, look, round};
use crate::scene::Rgb;
use crate::vfx::{Colours, Curve, Stop};
use egui::{
    Align2, Color32, CursorIcon, Key, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

const MOST: usize = 8;

/// Shapes that are needed again and again.
const SHAPES: [(&str, &[[f32; 2]]); 7] = [
    ("Always the same", &[[0.0, 1.0], [1.0, 1.0]]),
    (
        "Comes and goes",
        &[[0.0, 0.0], [0.2, 1.0], [0.7, 0.7], [1.0, 0.0]],
    ),
    ("A flash", &[[0.0, 1.0], [0.25, 0.35], [1.0, 0.0]]),
    ("Gets less", &[[0.0, 1.0], [1.0, 0.0]]),
    ("Gets more", &[[0.0, 0.0], [1.0, 1.0]]),
    (
        "Opens fast",
        &[[0.0, 0.0], [0.25, 0.62], [0.6, 0.9], [1.0, 1.0]],
    ),
    (
        "Blinks",
        &[
            [0.0, 0.0],
            [0.2, 1.0],
            [0.4, 0.1],
            [0.6, 1.0],
            [0.8, 0.1],
            [1.0, 0.0],
        ],
    ),
];

const PALETTES: [(&str, &[(f32, u32)]); 8] = [
    (
        "Fire",
        &[
            (0.0, 0xffb347),
            (0.3, 0xff7a18),
            (0.65, 0xe03a08),
            (1.0, 0x5a1004),
        ],
    ),
    ("Ice", &[(0.0, 0xffffff), (0.4, 0xa8e4ff), (1.0, 0x3a8cff)]),
    (
        "Magic",
        &[(0.0, 0xf4e0ff), (0.4, 0xa060ff), (1.0, 0x3a18b0)],
    ),
    (
        "Poison",
        &[(0.0, 0xe8ff80), (0.5, 0x7fc828), (1.0, 0x2c5a14)],
    ),
    ("Gold", &[(0.0, 0xfff0c0), (0.4, 0xffc040), (1.0, 0xc06a10)]),
    ("Heal", &[(0.0, 0xe8ffd8), (0.5, 0x60e890), (1.0, 0x18905a)]),
    (
        "Blood moon",
        &[(0.0, 0xffc0a0), (0.35, 0xff2a3c), (1.0, 0x40081c)],
    ),
    (
        "Smoke",
        &[(0.0, 0x3a3633), (0.5, 0x6a6663), (1.0, 0xa09c98)],
    ),
];

/// Which point is held or chosen. Kept by egui, so that the page doesn't have to.
fn held(ui: &Ui, id: egui::Id) -> Option<usize> {
    ui.data(|d| d.get_temp::<Option<usize>>(id)).flatten()
}
fn hold(ui: &Ui, id: egui::Id, n: Option<usize>) {
    ui.data_mut(|d| d.insert_temp(id, n));
}
fn removes(ui: &Ui, a: &Response) -> bool {
    a.secondary_clicked()
        || a.double_clicked()
        || a.hovered() && ui.input(|i| i.key_pressed(Key::Delete))
}

/// How much over time. Press to add a point, pull it, and double-click it to take it away.
pub fn curve(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut Curve) -> bool {
    let old = v.clone();
    ui.push_id(name, |ui| {
        w::label(ui, c, name);
        let (r, a) =
            ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::click_and_drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let inner = r.shrink2(vec2(12.0, 12.0));
        let at = |p: [f32; 2]| {
            pos2(
                inner.left() + p[0] * inner.width(),
                inner.bottom() - p[1] * inner.height(),
            )
        };
        let back = |p: Pos2| {
            [
                ((p.x - inner.left()) / inner.width()).clamp(0.0, 1.0),
                ((inner.bottom() - p.y) / inner.height()).clamp(0.0, 1.0),
            ]
        };
        let near = |p: Pos2, v: &Curve| {
            v.0.iter()
                .enumerate()
                .map(|(i, q)| (i, at(*q).distance(p)))
                .filter(|n| n.1 < 15.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|n| n.0)
        };
        let (mouse, down) = (a.interact_pointer_pos(), a.is_pointer_button_down_on());
        let mut point = held(ui, a.id);
        if let Some(m) = mouse {
            if removes(ui, &a) {
                if let Some(i) = near(m, v).filter(|_| v.0.len() > 1) {
                    v.0.remove(i);
                }
                point = None;
            } else if down && ui.input(|i| i.pointer.primary_down()) {
                if point.is_none_or(|i| i >= v.0.len()) {
                    point = near(m, v);
                    if point.is_none() && v.0.len() < MOST {
                        let p = back(m);
                        let i = v.0.iter().position(|q| q[0] > p[0]).unwrap_or(v.0.len());
                        v.0.insert(i, p);
                        point = Some(i);
                    }
                }
                // A press alone moves nothing that is already there.
                if let Some(i) = point.filter(|_| a.dragged()) {
                    let p = back(m);
                    let low = if i > 0 { v.0[i - 1][0] } else { 0.0 };
                    let high = v.0.get(i + 1).map_or(1.0, |q| q[0]);
                    let tidy = |v: f32| (v * 100.0).round() / 100.0;
                    v.0[i] = [tidy(p[0]).clamp(low, high), tidy(p[1])];
                }
            }
        }
        if !down {
            point = None;
        }
        hold(ui, a.id, point);

        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, round(w::CORNER), c.fill);
        for i in 0..=4 {
            let x = inner.left() + inner.width() * i as f32 / 4.0;
            p.vline(
                x,
                inner.y_range(),
                Stroke::new(1.0, c.dots.gamma_multiply(0.35)),
            );
        }
        p.hline(
            inner.x_range(),
            inner.bottom(),
            Stroke::new(1.0, c.dots.gamma_multiply(0.6)),
        );
        under(&p, inner, v, ORANGE, if c.dark { 0.34 } else { 0.24 });
        let hover = a.hover_pos().filter(|_| !down).and_then(|m| near(m, v));
        for (i, q) in v.0.iter().enumerate() {
            let on = point == Some(i) || hover == Some(i);
            p.circle(
                at(*q),
                if on { 7.0 } else { 5.0 },
                c.panel,
                Stroke::new(2.5, ORANGE),
            );
        }
        if let Some(q) = point.and_then(|i| v.0.get(i)) {
            let words = format!(
                "{} %  at  {} %",
                w::plain(q[1] * 100.0, 0),
                w::plain(q[0] * 100.0, 0)
            );
            let (side, x) = if q[0] > 0.6 {
                (Align2::LEFT_TOP, r.left() + 10.0)
            } else {
                (Align2::RIGHT_TOP, r.right() - 10.0)
            };
            look::text(
                &p,
                pos2(x, r.top() + 7.0),
                side,
                &words,
                12.5,
                550.0,
                c.muted,
            );
        }
        if a.hovered() {
            ui.ctx()
                .set_cursor_icon(if hover.is_some() || point.is_some() {
                    CursorIcon::Grab
                } else {
                    CursorIcon::Crosshair
                });
        }
        let words = format!("{hint}. Press to add a point, double-click one to take it away");
        a.on_hover_ui(|ui| w::tip(ui, c, &words));

        // Ready shapes.
        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let wide = (q.width() - 6.0 * (SHAPES.len() - 1) as f32) / SHAPES.len() as f32;
        for (i, (name, points)) in SHAPES.iter().enumerate() {
            let b = Rect::from_min_size(
                q.min + vec2(i as f32 * (wide + 6.0), 0.0),
                vec2(wide, q.height()),
            );
            let a = look::tap(ui, name, b);
            let p = ui.painter();
            p.rect_filled(b, round(8.0), look::hover(c, c.fill, look::lit(ui, &a)));
            under(
                p,
                b.shrink2(vec2(6.0, 6.0)),
                &Curve(points.to_vec()),
                if a.hovered() { ORANGE } else { c.muted },
                0.2,
            );
            if a.clicked() {
                *v = Curve(points.to_vec());
            }
            a.on_hover_ui(|ui| w::tip(ui, c, name));
        }
    });
    *v != old
}

/// The line of a curve, and a tint below it.
pub fn under(p: &egui::Painter, r: Rect, v: &Curve, color: Color32, tint: f32) {
    let at = |p: [f32; 2]| pos2(r.left() + p[0] * r.width(), r.bottom() - p[1] * r.height());
    let (Some(first), Some(last)) = (v.0.first(), v.0.last()) else {
        return;
    };
    let points: Vec<Pos2> = std::iter::once([0.0, first[1]])
        .chain(v.0.iter().copied())
        .chain([[1.0, last[1]]])
        .map(at)
        .collect();
    let mut m = Mesh::default();
    for w in points.windows(2) {
        let n = m.vertices.len() as u32;
        for (q, t) in [
            (w[0], 1.0),
            (w[1], 1.0),
            (pos2(w[0].x, r.bottom()), 0.25),
            (pos2(w[1].x, r.bottom()), 0.25),
        ] {
            m.colored_vertex(q, color.gamma_multiply(tint * t));
        }
        m.indices.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
    }
    p.add(Shape::mesh(m));
    p.add(Shape::line(points, Stroke::new(2.0, color)));
}

/// A bar of these colours from left to right.
pub fn ribbon(p: &egui::Painter, r: Rect, v: &Colours, strength: Option<&Curve>) {
    let n = 28;
    let mut m = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let k = strength.map_or(1.0, |s| 0.25 + 0.75 * s.at(t));
        let color = w::paint(Rgb::from_linear(v.at(t))).gamma_multiply(k);
        let x = r.left() + t * r.width();
        m.colored_vertex(pos2(x, r.top()), color);
        m.colored_vertex(pos2(x, r.bottom()), color);
        if i > 0 {
            let k = i * 2;
            m.indices.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
        }
    }
    p.add(Shape::mesh(m));
}

/// Colours over time. Press the bar to add one, pull the dots below it, and double-click one to take it away.
pub fn colours(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut Colours) -> bool {
    let old = v.clone();
    ui.push_id(name, |ui| {
        w::label(ui, c, name);
        let (r, a) =
            ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click_and_drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let bar = Rect::from_min_max(r.min + vec2(0.0, 2.0), pos2(r.right(), r.top() + 32.0));
        let inner = bar.shrink2(vec2(11.0, 0.0));
        let x = |t: f32| inner.left() + t * inner.width();
        let y = bar.bottom() + 14.0;
        let near = |p: Pos2, v: &Colours| {
            v.0.iter()
                .enumerate()
                .map(|(i, s)| (i, (x(s.at) - p.x).abs()))
                .filter(|n| n.1 < 12.0 && p.y > bar.bottom() - 4.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|n| n.0)
        };
        let (pulled, picked) = (a.id.with("pulled"), a.id.with("picked"));
        let mut chosen = held(ui, picked).unwrap_or(0);
        let mut pull = held(ui, pulled);
        if let Some(m) = a.interact_pointer_pos() {
            let t = ((m.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
            if removes(ui, &a) {
                if let Some(i) = near(m, v).filter(|_| v.0.len() > 1) {
                    v.0.remove(i);
                }
                pull = None;
            } else if a.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) {
                if pull.is_none_or(|i| i >= v.0.len()) {
                    pull = near(m, v);
                    if pull.is_none() && v.0.len() < MOST {
                        let i = v.0.iter().position(|q| q.at > t).unwrap_or(v.0.len());
                        v.0.insert(
                            i,
                            Stop {
                                at: (t * 100.0).round() / 100.0,
                                color: Rgb::from_linear(v.at(t)),
                            },
                        );
                        pull = Some(i);
                    }
                }
                if let Some(i) = pull {
                    chosen = i;
                    if a.dragged() {
                        let low = if i > 0 { v.0[i - 1].at } else { 0.0 };
                        let high = v.0.get(i + 1).map_or(1.0, |q| q.at);
                        v.0[i].at = ((t * 100.0).round() / 100.0).clamp(low, high);
                    }
                }
            }
        }
        if !a.is_pointer_button_down_on() {
            pull = None;
        }
        chosen = chosen.min(v.0.len() - 1);
        hold(ui, pulled, pull);
        hold(ui, picked, Some(chosen));

        let p = ui.painter();
        p.rect_filled(bar, round(w::CORNER), w::paint(v.0[0].color));
        // Round at both ends, and the colours in between.
        let end = v.0[v.0.len() - 1].color;
        p.rect_filled(
            Rect::from_min_max(pos2(bar.center().x, bar.top()), bar.max),
            round(w::CORNER),
            w::paint(end),
        );
        ribbon(p, inner, v, None);
        p.rect_stroke(
            bar,
            round(w::CORNER),
            Stroke::new(1.0, c.ink.gamma_multiply(0.12)),
            StrokeKind::Inside,
        );
        for (i, s) in v.0.iter().enumerate() {
            let (q, on) = (pos2(x(s.at), y), i == chosen);
            p.add(Shape::convex_polygon(
                vec![
                    q + vec2(-4.5, -7.0),
                    q + vec2(0.0, -12.5),
                    q + vec2(4.5, -7.0),
                ],
                if on { ORANGE } else { c.muted },
                Stroke::NONE,
            ));
            p.circle(
                q,
                if on { 9.0 } else { 7.5 },
                w::paint(s.color),
                Stroke::new(
                    if on { 2.5 } else { 1.5 },
                    if on { ORANGE } else { c.muted },
                ),
            );
        }
        let words =
            format!("{hint}. Press the bar to add a colour, double-click a dot to take it away");
        a.on_hover_ui(|ui| w::tip(ui, c, &words));
        let words = if v.0.len() == 1 {
            "Its colour".to_string()
        } else {
            format!("Colour {} of {}", chosen + 1, v.0.len())
        };
        w::color(ui, c, &words, "", &mut v.0[chosen].color);

        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let wide = (q.width() - 6.0 * (PALETTES.len() - 1) as f32) / PALETTES.len() as f32;
        for (i, (name, all)) in PALETTES.iter().enumerate() {
            let b = Rect::from_min_size(
                q.min + vec2(i as f32 * (wide + 6.0), 0.0),
                vec2(wide, q.height()),
            );
            let a = look::tap(ui, name, b);
            let these = Colours(
                all.iter()
                    .map(|(at, c)| Stop {
                        at: *at,
                        color: Rgb::hex(*c),
                    })
                    .collect(),
            );
            let p = ui.painter();
            ribbon(
                p,
                b.shrink2(vec2(0.0, 3.0 - 3.0 * look::lit(ui, &a))),
                &these,
                None,
            );
            look::focus(p, &a, b, 4.0);
            if a.clicked() {
                *v = these;
            }
            a.on_hover_ui(|ui| w::tip(ui, c, name));
        }
        ui.add_space(4.0);
    });
    *v != old
}

/// The same place for something that is only pressed, such as the pictures of particles.
pub fn cells(ui: &mut Ui, count: usize, side: f32) -> (Rect, usize, f32) {
    let wide = ui.available_width();
    let n = ((wide + 6.0) / (side + 6.0)).floor().max(1.0) as usize;
    let side = (wide - 6.0 * (n - 1) as f32) / n as f32;
    let (r, _) = ui.allocate_exact_size(
        Vec2::new(wide, count.div_ceil(n) as f32 * (side + 6.0)),
        Sense::hover(),
    );
    (r, n, side)
}

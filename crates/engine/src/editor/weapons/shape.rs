//! The part of a skin's settings that gives weapons another shape: bodies made of forms, and shells over the plain weapon.
//! Outlines are pulled by hand on a small side view. The weapon is only made anew when a corner is let go.

use super::named;
use crate::arms::{
    self,
    body::{self, AREAS, Body, Form, LIKE},
    shell::{Shell, WHERE},
    skin::Skin,
};
use crate::editor::scene::chip;
use crate::editor::widgets::{self as w, Kind, Palette, icon, round, spoken};
use crate::living::PAINTS;
use egui::{Id, Pos2, Sense, Shape, Stroke, Ui, Vec2, vec2};

use crate::arms::shell::MAX_SHELLS as SHELLS;
/// A shell counts along a weapon from -1 to 1. This draws it about as long as it is.
const LONG: f32 = 42.0;

pub(super) fn settings(ui: &mut Ui, c: &Palette, s: &mut Skin) {
    let mut gone = None;
    for (i, b) in s.bodies.iter_mut().enumerate() {
        let name = b.fits.first().map_or("nothing yet".into(), |n| spoken(n));
        let more = if b.fits.len() > 1 {
            format!(" and {} more", b.fits.len() - 1)
        } else {
            String::new()
        };
        ui.push_id(("body", i), |ui| {
            w::section(
                ui,
                c,
                &format!("Shape: {name}{more}"),
                icon::GEM,
                false,
                |ui| {
                    body_settings(ui, c, b);
                    if w::wide(
                        ui,
                        c,
                        "Take this shape away",
                        Some(icon::TRASH),
                        Kind::Plain,
                    ) {
                        gone = Some(i);
                    }
                },
            )
        });
    }
    if let Some(i) = gone {
        s.bodies.remove(i);
    }
    if s.bodies.len() < body::MAX_BODIES
        && w::wide(
            ui,
            c,
            "Add a shape for some weapons",
            Some(icon::PLUS),
            Kind::Plain,
        )
    {
        // The first weapon that has none yet.
        let free = arms::ALL
            .iter()
            .map(|a| a.name)
            .find(|n| like(n).is_some() && !s.bodies.iter().any(|b| b.fits.iter().any(|f| f == n)));
        let name = free.unwrap_or("rifle");
        s.bodies.push(Body {
            fits: vec![name.into()],
            like: like(name).unwrap_or("rifle").into(),
            forms: vec![fresh(like(name).unwrap_or("rifle"))],
            ..Default::default()
        });
    }
    w::section(
        ui,
        c,
        "Plates over the plain weapon",
        icon::GEM,
        false,
        |ui| {
            w::about(ui, c, "For weapons without a shape of their own");
            ui.push_id("shells", |ui| shells(ui, c, &mut s.shells));
        },
    );
}

/// What the shape of a weapon is best drawn for.
fn like(name: &str) -> Option<&'static str> {
    Some(match name {
        "knife" | "fold-knife" | "claw-knife" | "short-sword" | "hatchet" => "knife",
        "pistol" | "heavy-pistol" | "machine-pistol" => "pistol",
        "rifle" | "carbine" | "marksman-rifle" | "sniper-rifle" | "machine-gun" | "smg"
        | "shotgun" => "rifle",
        _ => return None,
    })
}

/// A plain plate to start from, where it can be seen.
fn fresh(like: &str) -> Form {
    let (x, y) = match like {
        "knife" => ((6.0, 18.0), (2.0, 5.0)),
        "pistol" => ((0.0, 12.0), (5.5, 9.0)),
        _ => ((18.0, 42.0), (4.5, 10.5)),
    };
    Form {
        outline: vec![
            [x.0, y.0, 0.5],
            [x.0, y.1, 0.5],
            [x.1, y.1, 0.5],
            [x.1, y.0, 0.5],
        ],
        ..Default::default()
    }
}

fn chosen(ui: &Ui, id: Id, count: usize) -> usize {
    ui.data(|d| d.get_temp::<usize>(id))
        .unwrap_or(0)
        .min(count.saturating_sub(1))
}

fn body_settings(ui: &mut Ui, c: &Palette, b: &mut Body) {
    let flip = |v: &mut Vec<String>, name: &str| match v.iter().position(|n| n == name) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(name.into()),
    };
    w::label(ui, c, "For these weapons");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(5.0);
        for a in arms::ALL.iter().filter(|a| like(a.name).is_some()) {
            if chip(ui, c, &spoken(a.name), b.fits.iter().any(|f| f == a.name)) {
                flip(&mut b.fits, a.name);
            }
        }
    });
    let all: Vec<(&str, &str)> = LIKE
        .iter()
        .map(|l| (l.0, "On other weapons it is stretched to fit"))
        .collect();
    named(ui, c, "Drawn for the", &all, &mut b.like);
    w::label(ui, c, "Leave out of the plain weapon");
    ui.push_id("without", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(5.0);
            for (name, _) in AREAS {
                if chip(ui, c, &spoken(name), b.without.iter().any(|n| n == name)) {
                    flip(&mut b.without, name);
                    // Something has to take the place of what moves.
                    if matches!(name, "magazine" | "action")
                        && b.without.iter().any(|n| n == name)
                        && !b.forms.iter().any(|f| f.part == name)
                        && b.forms.len() < body::MAX_FORMS
                    {
                        b.forms.push(Form {
                            part: name.into(),
                            ..fresh(&b.like)
                        });
                    }
                }
            }
        })
    });

    let id = ui.scope_id().with("form");
    let mut now = chosen(ui, id, b.forms.len());
    w::label(ui, c, "Forms");
    ui.push_id("forms", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(5.0);
            for i in 0..b.forms.len() {
                if chip(ui, c, &format!("{}", i + 1), i == now) {
                    now = i;
                }
            }
        })
    });
    if !b.forms.is_empty() {
        let others: Vec<Vec<Vec2>> = b
            .forms
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != now)
            .map(|(_, f)| f.outline.iter().map(|p| vec2(p[0], p[1])).collect())
            .collect();
        let f = &mut b.forms[now];
        let mut take = false;
        let mut twice = false;
        ui.push_id(("form", now), |ui| {
            let mut points: Vec<[f32; 3]> = f.outline.clone();
            if outline(ui, c, &mut points, true, 40, &others) {
                f.outline = points;
            }
            form_settings(ui, c, f);
            twice = w::wide(ui, c, "Duplicate this form", Some(icon::COPY), Kind::Plain);
            take = w::wide(ui, c, "Take this form away", Some(icon::TRASH), Kind::Plain);
        });
        if twice && b.forms.len() < body::MAX_FORMS {
            b.forms.insert(now + 1, b.forms[now].clone());
            now += 1;
        } else if take {
            b.forms.remove(now);
        }
    }
    if b.forms.len() < body::MAX_FORMS && w::wide(ui, c, "Add a form", Some(icon::PLUS), Kind::Main)
    {
        b.forms.push(fresh(&b.like));
        now = b.forms.len() - 1;
    }
    ui.data_mut(|d| d.insert_temp(id, now));
    // Without its last form, a part comes back as it is on the plain weapon.
    let forms = &b.forms;
    b.without.retain(|n| {
        !matches!(n.as_str(), "magazine" | "action") || forms.iter().any(|f| f.part == *n)
    });
    if !b.shells.is_empty() {
        w::label(ui, c, "Plates on it");
        ui.push_id("plates", |ui| shells(ui, c, &mut b.shells));
    }
}

fn paint(ui: &mut Ui, c: &Palette, name: &str, none: Option<&str>, v: &mut String) {
    let mut all: Vec<(String, String)> = none
        .iter()
        .map(|n| (n.to_string(), String::new()))
        .collect();
    let first = all.len();
    all.extend(PAINTS.iter().map(|p| (spoken(p.0), p.1.to_string())));
    let now = if v.is_empty() {
        none.unwrap_or("None").to_string()
    } else {
        spoken(v)
    };
    if let Some(i) = w::list(ui, c, name, "", &now, &all) {
        *v = if i < first {
            String::new()
        } else {
            PAINTS[i - first].0.into()
        };
    }
}

fn form_settings(ui: &mut Ui, c: &Palette, f: &mut Form) {
    paint(ui, c, "Colour", None, &mut f.paint);
    paint(
        ui,
        c,
        "Colour of its edge",
        Some("The same"),
        &mut f.edge_paint,
    );
    named(
        ui,
        c,
        "Moves with the",
        &[
            ("body", "Stays on the weapon"),
            ("magazine", "Goes out when loading"),
            ("action", "Jumps back with a shot"),
        ],
        &mut f.part,
    );
    w::slider_to(
        ui,
        c,
        "Wide",
        "From its left to its right side",
        &mut f.wide,
        (0.2, 6.0),
        (0.05, 12.0),
        " cm",
        Some(3.0),
    );
    w::slider_to(
        ui,
        c,
        "Slanted edge",
        "How far the slant goes in. Where both sides meet there is a sharp ridge",
        &mut f.bevel,
        (0.05, 4.0),
        (0.02, 8.0),
        " cm",
        Some(0.8),
    );
    w::slider_to(
        ui,
        c,
        "Wide at the edge",
        "0 is sharp as a blade",
        &mut f.rim,
        (0.0, 4.0),
        (0.0, 12.0),
        " cm",
        Some(1.2),
    );
    f.rim = f.rim.min(f.wide);
    w::slider(
        ui,
        c,
        "Round",
        "From a flat slant to a round one",
        &mut f.round,
        (0.0, 1.0),
        "",
        Some(0.0),
    );
    w::slider_to(
        ui,
        c,
        "To both sides",
        "0 is one in the middle. Otherwise there are two, this far out",
        &mut f.out,
        (0.0, 4.0),
        (0.0, 10.0),
        " cm",
        Some(0.0),
    );
}

fn shells(ui: &mut Ui, c: &Palette, v: &mut Vec<Shell>) {
    let id = ui.scope_id().with("shell");
    let mut now = chosen(ui, id, v.len());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(5.0);
        for i in 0..v.len() {
            if chip(ui, c, &format!("{}", i + 1), i == now) {
                now = i;
            }
        }
    });
    if !v.is_empty() {
        let wide =
            |s: &Shell| -> Vec<Vec2> { s.path.iter().map(|p| vec2(p[0] * LONG, p[1])).collect() };
        let others: Vec<Vec<Vec2>> = v
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != now)
            .map(|(_, s)| wide(s))
            .collect();
        let s = &mut v[now];
        let (mut take, mut twice) = (false, false);
        ui.push_id(("shell", now), |ui| {
            let mut points: Vec<[f32; 3]> = wide(s).iter().map(|p| [p.x, p.y, 0.0]).collect();
            if outline(ui, c, &mut points, false, 12, &others) {
                s.path = points
                    .iter()
                    .map(|p| [(p[0] / LONG).clamp(-1.5, 1.5), p[1].clamp(-30.0, 30.0)])
                    .collect();
            }
            named(ui, c, "Where", &WHERE, &mut s.on);
            paint(ui, c, "Colour", None, &mut s.paint);
            paint(ui, c, "Rim", Some("None"), &mut s.trim);
            paint(ui, c, "Line along it", Some("None"), &mut s.line);
            // Wide and narrow places stay in their relation.
            let most = s.width.iter().copied().fold(0.0, f32::max);
            let mut want = most;
            if w::slider_to(
                ui,
                c,
                "Wide",
                "At its widest place",
                &mut want,
                (0.2, 12.0),
                (0.1, 20.0),
                " cm",
                None,
            ) {
                s.width
                    .iter_mut()
                    .for_each(|w| *w = if most > 0.0 { *w * want / most } else { want });
            }
            w::slider_to(
                ui,
                c,
                "Above the weapon",
                "",
                &mut s.out,
                (0.0, 3.0),
                (0.0, 10.0),
                " cm",
                None,
            );
            w::slider_to(
                ui,
                c,
                "Arched",
                "How much higher its middle is than its edges",
                &mut s.bulge,
                (0.0, 3.0),
                (0.0, 10.0),
                " cm",
                None,
            );
            w::slider(
                ui,
                c,
                "Ridge",
                "0 is round and 1 a sharp ridge",
                &mut s.ridge,
                (0.0, 1.0),
                "",
                None,
            );
            let mut copies = s.copies as f32;
            if w::slider(ui, c, "Copies", "", &mut copies, (1.0, 8.0), "", Some(1.0)) {
                s.copies = copies.round() as u32;
            }
            twice = w::wide(ui, c, "Duplicate this plate", Some(icon::COPY), Kind::Plain);
            take = w::wide(
                ui,
                c,
                "Take this plate away",
                Some(icon::TRASH),
                Kind::Plain,
            );
        });
        if twice && v.len() < SHELLS {
            v.insert(now + 1, v[now].clone());
            now += 1;
        } else if take {
            v.remove(now);
        }
    }
    if v.len() < SHELLS && w::wide(ui, c, "Add a plate", Some(icon::PLUS), Kind::Main) {
        v.push(Shell::default());
        now = v.len() - 1;
    }
    ui.data_mut(|d| d.insert_temp(id, now));
}

/// A side view whose corners can be pulled. A point between two corners makes a new one, and a double click takes one away.
/// Gives back true when something has changed for good.
fn outline(
    ui: &mut Ui,
    c: &Palette,
    points: &mut Vec<[f32; 3]>,
    closed: bool,
    most: usize,
    others: &[Vec<Vec2>],
) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
    let id = ui.scope_id().with("outline");
    let (mut low, mut high) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
    for p in points.iter() {
        low = vec2(low.x.min(p[0]), low.y.min(p[1]));
        high = vec2(high.x.max(p[0]), high.y.max(p[1]));
    }
    let middle = (low + high) * 0.5;
    let size = (high - low).max(Vec2::splat(4.0)) * 1.35;
    let k = (r.width() / size.x).min(r.height() / size.y);
    let to = |p: Vec2| -> Pos2 { r.center() + vec2(p.x - middle.x, middle.y - p.y) * k };
    let p = ui.painter().with_clip_rect(r);
    p.rect_filled(r, round(w::CORNER), c.fill);
    for o in others {
        let line: Vec<Pos2> = o.iter().map(|q| to(*q)).collect();
        p.add(if closed {
            Shape::closed_line(line, Stroke::new(1.0, c.muted.gamma_multiply(0.45)))
        } else {
            Shape::line(line, Stroke::new(1.0, c.muted.gamma_multiply(0.45)))
        });
    }
    // A corner on its way, which isn't part of the skin yet.
    let moving: Option<(usize, Vec2)> = ui.data(|d| d.get_temp(id));
    let mut show: Vec<Vec2> = points.iter().map(|p| vec2(p[0], p[1])).collect();
    if let Some((i, by)) = moving
        && let Some(q) = show.get_mut(i)
    {
        *q += by;
    }
    let line: Vec<Pos2> = show.iter().map(|q| to(*q)).collect();
    p.add(if closed {
        Shape::closed_line(line.clone(), Stroke::new(2.0, c.main))
    } else {
        Shape::line(line.clone(), Stroke::new(2.0, c.main))
    });

    let corner = id.with("corner");
    let at = ui
        .data(|d| d.get_temp::<usize>(corner))
        .unwrap_or(0)
        .min(points.len().saturating_sub(1));
    let (mut chosen, mut changed, mut away, mut new) = (at, false, None, None);
    let count = points.len();
    for i in 0..if closed {
        count
    } else {
        count.saturating_sub(1)
    } {
        if count >= most {
            break;
        }
        let j = (i + 1) % count;
        let q = line[i] + (line[j] - line[i]) * 0.5;
        if line[i].distance(line[j]) < 26.0 {
            continue;
        }
        let a = ui
            .interact(
                egui::Rect::from_center_size(q, Vec2::splat(12.0)).intersect(r),
                id.with(("between", i)),
                Sense::click(),
            )
            .on_hover_text("Add a corner here");
        p.circle(
            q,
            if a.hovered() { 4.5 } else { 2.5 },
            c.fill,
            Stroke::new(1.0, c.main),
        );
        if a.clicked() {
            new = Some(i);
        }
    }
    for i in 0..count {
        let a = ui.interact(
            egui::Rect::from_center_size(line[i], Vec2::splat(15.0)).intersect(r),
            id.with(("corner", i)),
            Sense::click_and_drag(),
        );
        if a.clicked() || a.drag_started() {
            chosen = i;
        }
        if a.dragged() {
            let d = a.drag_delta() / k;
            let by = moving.filter(|m| m.0 == i).map_or(Vec2::ZERO, |m| m.1) + vec2(d.x, -d.y);
            ui.data_mut(|m| m.insert_temp(id, (i, by)));
        }
        if a.drag_stopped() {
            if let Some((_, by)) = moving.filter(|m| m.0 == i) {
                points[i][0] = (points[i][0] + by.x).clamp(-60.0, 110.0);
                points[i][1] = (points[i][1] + by.y).clamp(-40.0, 40.0);
                changed = true;
            }
            ui.data_mut(|m| m.remove::<(usize, Vec2)>(id));
        }
        if a.double_clicked() && count > if closed { 3 } else { 2 } {
            away = Some(i);
        }
        p.circle(
            line[i],
            if i == at || a.hovered() { 6.0 } else { 4.5 },
            if i == at { c.main } else { c.fill },
            Stroke::new(1.5, c.main),
        );
    }
    if let Some(i) = away {
        points.remove(i);
        changed = true;
    } else if let Some(i) = new {
        let (a, b) = (points[i], points[(i + 1) % count]);
        points.insert(i + 1, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, 0.0]);
        chosen = i + 1;
        changed = true;
    }
    ui.data_mut(|d| d.insert_temp(corner, chosen));
    w::about(
        ui,
        c,
        "Pull a corner. Click between two for a new one, and twice on one to take it away",
    );
    if closed && let Some(q) = points.get_mut(chosen) {
        changed |= w::slider_to(
            ui,
            c,
            "Rounding of this corner",
            "",
            &mut q[2],
            (0.0, 8.0),
            (0.0, 40.0),
            " cm",
            Some(0.0),
        );
    }
    changed
}

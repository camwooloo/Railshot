//! The page for graphics: the open scene large, presets below it, and every graphics option by the name people know.

use super::widgets::{self as w, Palette, icon, look, spoken};
use super::{Action, Editor, Facts};
use crate::doc::Doc;
use crate::graphics::{self as g, At, Cost, GROUPS, Item, RECIPES};
use crate::look::{Environment, Knob, Tone};
use crate::reflex::Reflex;
use crate::render::{Quality, Upscale};
use egui::{Align2, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde_json::{Map, Value, json};
use std::path::Path;

#[derive(Default)]
pub struct Page {
    find: String,
    /// What the card at the bottom explains.
    shown: Option<&'static str>,
}

fn group_icon(name: &str) -> &'static str {
    match name {
        "speed and smoothness" => icon::SPEED,
        "materials" => icon::BALL,
        "light" => icon::LAMP,
        "shadows" => icon::SPLIT,
        "reflections" => icon::GEM,
        "air and weather" => icon::FOG,
        "geometry" => icon::CUBE,
        "land and distance" => icon::LAND,
        "camera and lens" => icon::FILM,
        "colour" => icon::LOOK,
        _ => icon::BRUSH,
    }
}

const WIDE: f32 = 372.0;
const CARD: f32 = 142.0;

impl Editor {
    pub(super) fn graphics_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        let right = Rect::from_min_max(pos2(body.right() - WIDE - 14.0, body.top() + 14.0), body.max - Vec2::splat(14.0));
        self.look_about(ui, body);
        super::scene::speed(ui, &c, body.min + Vec2::splat(14.0), facts, actions);
        self.compare(ui, pos2(right.left() - 14.0, body.top() + 14.0), doc);
        self.recipes(ui, Rect::from_min_max(pos2(body.left() + 14.0, body.bottom() - 112.0), pos2(right.left() - 14.0, body.bottom() - 14.0)), doc, facts, actions);

        w::float(ui, &c, right, 24.0);
        let y = right.top() + 32.0;
        look::text(ui.painter(), pos2(right.left() + 18.0, y), Align2::LEFT_CENTER, "Graphics", 18.0, 600.0, c.ink);
        let count = GROUPS.iter().map(|g| g.items.len()).sum::<usize>();
        look::text(ui.painter(), pos2(right.right() - 18.0, y), Align2::RIGHT_CENTER, &format!("{count} options"), 14.0, 400.0, c.muted);
        let q = Rect::from_min_size(pos2(right.left() + 12.0, y + 24.0), vec2(right.width() - 24.0, 36.0));
        w::field(ui, &c, q, &mut self.graphics.find, "Find an option, such as SSAO or motion blur", Some(icon::SEARCH));

        let card = Rect::from_min_max(pos2(right.left() + 10.0, right.bottom() - CARD - 10.0), right.max - Vec2::splat(10.0));
        let list = Rect::from_min_max(pos2(right.left() + 12.0, q.bottom() + 10.0), pos2(right.right() - 10.0, card.top() - 8.0));
        let old = doc.scene.environment.clone();
        let (mut env, mut changes) = (old.clone(), Map::new());
        w::column(ui, "graphics options", list, |ui| self.options(ui, &mut env, doc, facts, &mut changes, actions));
        // While somebody compares, the scene wears the look from before.
        if env != old && !self.comparing() {
            doc.edit_environment(env);
        }
        if !changes.is_empty() {
            choose(doc, &changes, actions);
        }
        explain(ui, &c, card, self.graphics.shown.and_then(g::find), &mut doc.scene.environment.clone());
        self.head(ui, head, doc, actions);
    }

    /// Everything at once, in one press.
    fn recipes(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let inside = r.shrink(10.0);
        let width = (inside.width() + 8.0) / RECIPES.len() as f32 - 8.0;
        let (env, detail) = (json!(doc.scene.environment), json!(doc.detail));
        for (i, recipe) in RECIPES.iter().enumerate() {
            let q = Rect::from_min_size(pos2(inside.left() + i as f32 * (width + 8.0), inside.top()), vec2(width, inside.height()));
            let values = recipe.values();
            let on = values.iter().all(|(k, v)| {
                let now = match g::find(k).map(|i| i.at) {
                    Some(At::Look) => &env[k],
                    Some(At::Project(_)) => &detail[k],
                    _ => return *v == json!(facts.quality),
                };
                // Fractions come back from the scene a little different.
                match (now.as_f64(), v.as_f64()) {
                    (Some(a), Some(b)) => (a - b).abs() < 1e-4,
                    _ => now == v,
                }
            });
            let a = look::tap(ui, recipe.name, q);
            let p = ui.painter_at(q);
            p.rect_filled(q, look::round(16.0), look::hover(&c, c.fill, look::lit(ui, &a)));
            if on {
                p.rect_stroke(q, look::round(16.0), Stroke::new(2.0, look::ORANGE), StrokeKind::Inside);
            }
            look::text(&p, pos2(q.left() + 14.0, q.top() + 18.0), Align2::LEFT_CENTER, recipe.name, 16.0, 600.0, c.ink);
            look::lines(&p, pos2(q.left() + 14.0, q.top() + 31.0), Align2::LEFT_TOP, recipe.about, 12.5, 400.0, c.muted, q.width() - 22.0);
            look::focus(ui.painter(), &a, q, 16.0);
            if a.on_hover_text(recipe.about).clicked() {
                doc.commit();
                choose(doc, &values, actions);
                doc.commit();
            }
        }
    }

    fn options(&mut self, ui: &mut Ui, env: &mut Environment, doc: &Doc, facts: &Facts, changes: &mut Map<String, Value>, actions: &mut Vec<Action>) {
        let c = self.colours;
        let words = self.graphics.find.trim().to_lowercase();
        let (mut usual, detail) = (Environment::default(), json!(doc.detail));
        let mut found = false;
        for group in GROUPS {
            let these: Vec<&'static Item> = group.items.iter().filter(|i| words.is_empty() || i.fits(&words, i.about(&mut usual))).collect();
            if these.is_empty() {
                continue;
            }
            found = true;
            let shown = &mut self.graphics.shown;
            let add = |ui: &mut Ui| {
                for i in these {
                    let top = ui.cursor().top();
                    match i.at {
                        At::Look => knob(ui, &c, i, env, &mut usual, &doc.root, actions),
                        At::Project(steps) => {
                            let now = &detail[i.id];
                            let old = steps.iter().position(|s| serde_json::from_str::<Value>(s.1).is_ok_and(|v| v == *now || v == json!(0) && now.is_null())).unwrap_or(usize::MAX);
                            let mut n = old;
                            let all: Vec<(usize, &str)> = steps.iter().enumerate().map(|(k, s)| (k, s.0)).collect();
                            if w::choice(ui, &c, i.name, &mut n, &all) && n != old {
                                changes.insert(i.id.into(), serde_json::from_str(steps[n].1).unwrap_or_default());
                            }
                        }
                        At::Card => card(ui, &c, i, facts, actions),
                    }
                    let r = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
                    if ui.rect_contains_pointer(r) {
                        *shown = Some(i.id);
                    }
                }
            };
            if words.is_empty() {
                w::section(ui, &c, &spoken(group.name), group_icon(group.name), group.name == "materials", add);
            } else {
                w::label(ui, &c, &spoken(group.name));
                add(ui);
            }
        }
        if !found {
            w::about(ui, &c, "There is no option like that. Ask AI for it in your own words.");
        }
    }
}

/// Put changes where they belong.
fn choose(doc: &mut Doc, values: &Map<String, Value>, actions: &mut Vec<Action>) {
    let done = g::sort(values, &doc.detail).and_then(|wanted| {
        if let Some(q) = wanted.card.get("quality").and_then(Value::as_str).and_then(Quality::parse) {
            actions.push(Action::Quality(q));
        }
        if !wanted.look.is_empty() {
            let mut e = json!(doc.scene.environment);
            e.as_object_mut().into_iter().for_each(|e| e.extend(wanted.look.clone()));
            doc.edit_environment(serde_json::from_value(e).map_err(|e| e.to_string())?);
        }
        wanted.detail.map_or(Ok(()), |d| doc.set_detail(d))
    });
    if let Err(e) = done {
        actions.push(Action::Note(e));
    }
}

/// The pictures of skies there are, and a way to more.
pub(super) fn skies(ui: &mut Ui, c: &Palette, name: &str, v: &mut String, root: &Path, actions: &mut Vec<Action>) -> bool {
    let names = crate::dome::names(root);
    let mut all = vec![("None".to_string(), String::new())];
    all.extend(names.iter().map(|n| (spoken(n), String::new())));
    all.push(("Choose a file...".into(), String::new()));
    let now = if v.is_empty() { "None".into() } else { spoken(v) };
    match w::list(ui, c, name, "", &now, &all) {
        Some(0) => v.clear(),
        Some(n) if n <= names.len() => v.clone_from(&names[n - 1]),
        Some(_) => actions.push(Action::Sky),
        None => return false,
    }
    true
}

/// An option that belongs to the look of the scene.
fn knob(ui: &mut Ui, c: &Palette, i: &Item, env: &mut Environment, usual: &mut Environment, root: &Path, actions: &mut Vec<Action>) {
    let start = usual.all().into_iter().find(|s| s.name == i.id).and_then(|s| if let Knob::Number(v, _) = s.knob { Some(*v) } else { None });
    let Some(s) = env.all().into_iter().find(|s| s.name == i.id) else { return };
    match s.knob {
        Knob::Number(v, range) => w::slider(ui, c, i.name, "", v, range, "", start),
        Knob::Colour(v) => w::color(ui, c, i.name, "", v),
        Knob::Switch(v) => w::switch(ui, c, i.name, "", v),
        Knob::Sky(v) => skies(ui, c, i.name, v, root, actions),
        Knob::Curve(v) => w::choice(ui, c, i.name, v, &Tone::ALL.map(|t| (t, t.label()))),
    };
}

/// An option of the graphics card, where it has it.
fn card(ui: &mut Ui, c: &Palette, i: &Item, f: &Facts, actions: &mut Vec<Action>) {
    let missing = |ui: &mut Ui| w::about(ui, c, &format!("{}: not on this graphics card", i.name));
    match i.id {
        "quality" => {
            let mut q = f.quality;
            if w::choice(ui, c, i.name, &mut q, &Quality::ALL.map(|q| (q, q.label()))) {
                actions.push(Action::Quality(q));
            }
        }
        "upscale" => {
            let all: Vec<(String, String)> = Upscale::ALL.iter().map(|u| (u.label().to_string(), String::new())).collect();
            if let Some(n) = w::list(ui, c, i.name, "", f.upscale.label(), &all) {
                actions.push(Action::Upscale(Upscale::ALL[n]));
            }
        }
        "dlss" => match f.dlss {
            Some(mut on) => {
                if w::switch(ui, c, i.name, "", &mut on) {
                    actions.push(Action::Dlss(on));
                }
            }
            None => missing(ui),
        },
        "ray_tracing" => match f.rays {
            Some(mut on) => {
                if w::switch(ui, c, i.name, "", &mut on) {
                    actions.push(Action::Rays(on));
                }
            }
            None => missing(ui),
        },
        _ => match f.reflex {
            Some(mut mode) => {
                if w::choice(ui, c, i.name, &mut mode, &Reflex::ALL.map(|m| (m, m.label()))) {
                    actions.push(Action::Reflex(mode));
                }
            }
            None => missing(ui),
        },
    }
}

/// What the option under the mouse does, and what it costs.
fn explain(ui: &Ui, c: &Palette, r: Rect, item: Option<&Item>, env: &mut Environment) {
    let p = ui.painter_at(r);
    p.rect_filled(r, look::round(16.0), c.fill);
    let Some(i) = item else {
        let words = "Point at an option to read what it does and what it costs. Most are part of this scene's look, so each scene can have its own.";
        look::lines(&p, r.min + vec2(14.0, 14.0), Align2::LEFT_TOP, words, 13.5, 400.0, c.muted, r.width() - 28.0);
        return;
    };
    look::short(&p, pos2(r.left() + 14.0, r.top() + 18.0), i.name, 14.5, 600.0, c.ink, r.width() - 28.0);
    look::lines(&p, pos2(r.left() + 14.0, r.top() + 32.0), Align2::LEFT_TOP, i.about(env), 12.5, 400.0, c.muted, r.width() - 28.0);
    let y = r.bottom() - 15.0;
    p.rect_filled(Rect::from_min_max(pos2(r.left(), y - 13.0), r.max), look::round(16.0), c.fill);
    for k in 0..3 {
        let full = (k as u8) < match i.cost { Cost::Nothing => 0, Cost::Little => 1, Cost::Some => 2, Cost::Much => 3 };
        let bar = Rect::from_min_size(pos2(r.left() + 14.0 + k as f32 * 18.0, y - 2.5), vec2(15.0, 5.0));
        p.rect_filled(bar, look::round(2.5), if full { look::ORANGE } else { c.dots });
    }
    look::text(&p, pos2(r.left() + 74.0, y), Align2::LEFT_CENTER, i.cost.words(), 12.5, 500.0, c.ink);
}

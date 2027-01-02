//! The page for looks: the open scene large, all styles as pictures below it, and every setting of a look.

use super::widgets::{self as w, Kind, icon, look, spoken};
use super::{Action, Editor, Facts, history};
use crate::doc::Doc;
use crate::look::{Environment, Knob, Tone};
use egui::{
    Align2, Color32, Key, PointerButton, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};
use railshot_front::themes::LOOKS;

#[derive(Default)]
pub struct Page {
    /// The look from before, while somebody holds the button to compare.
    held: Option<Environment>,
    /// What to compare with: the look that the page was opened with.
    first: Option<(String, Environment)>,
    name: Option<String>,
    find: String,
    /// The styles and their settings, and the time of reading them. Own ones are files.
    styles: Vec<(String, String, Environment)>,
    read: f64,
}

/// What each group of settings is shown with.
fn group_icon(name: &str) -> &'static str {
    match name {
        "sky and sun" => icon::SUN,
        "light and shadow" => icon::LAMP,
        "air and weather" => icon::RAIN,
        "drawing" => icon::LOOK,
        _ => icon::EYE,
    }
}

impl Editor {
    pub(super) fn looks_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        facts: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        if self.looks.styles.is_empty() || self.time - self.looks.read > 4.0 {
            self.looks.styles = doc
                .graphics_styles()
                .into_iter()
                .filter_map(|(n, about)| Some((doc.graphics_style(&n).ok()?, n, about)))
                .map(|(e, n, a)| (n, a, e))
                .collect();
            self.looks.read = self.time;
        }
        if self.looks.first.as_ref().is_none_or(|f| f.0 != doc.file) {
            self.looks.first = Some((doc.file.clone(), doc.scene.environment.clone()));
        }
        let right = Rect::from_min_max(
            pos2(body.right() - 344.0, body.top() + 14.0),
            body.max - Vec2::splat(14.0),
        );
        let strip = Rect::from_min_max(
            pos2(body.left() + 14.0, body.bottom() - 164.0),
            pos2(right.left() - 14.0, body.bottom() - 14.0),
        );

        // Looking around works as in the scene.
        let r = ui.interact(body, ui.scope_id().with("room"), Sense::click_and_drag());
        if r.hovered() && ui.input(|i| i.pointer.secondary_pressed()) {
            (self.flying, self.glide) = (true, None);
        }
        if r.dragged_by(PointerButton::Primary) {
            self.glide = None;
            self.look(-r.drag_delta().x * 0.003, -r.drag_delta().y * 0.003);
        }
        if r.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta().y);
            self.eye += self.view().rot * glam::Vec3::NEG_Z * scroll * 0.012;
        }

        super::scene::speed(ui, &c, body.min + Vec2::splat(14.0), facts, actions);
        self.compare(ui, pos2(right.left() - 14.0, body.top() + 14.0), doc);
        self.strip(ui, strip, doc);

        w::float(ui, &c, right, 24.0);
        let top = self.look_head(ui, right, doc, actions);
        let list = Rect::from_min_max(
            pos2(right.left() + 12.0, top),
            right.max - Vec2::splat(10.0),
        );
        let old = doc.scene.environment.clone();
        let mut e = old.clone();
        w::column(ui, "look settings", list, |ui| {
            self.look_settings(ui, &mut e)
        });
        if e != old && self.looks.held.is_none() {
            doc.edit_environment(e);
        }
        self.head(ui, head, doc, actions);
    }

    /// Hold to see the look from before.
    fn compare(&mut self, ui: &mut Ui, corner: Pos2, doc: &mut Doc) {
        let c = self.colours;
        let Some((_, first)) = self.looks.first.clone() else {
            return;
        };
        if first == doc.scene.environment && self.looks.held.is_none() {
            return;
        }
        let (a, _) = look::pill(
            ui,
            &c,
            corner,
            true,
            40.0,
            Kind::Main,
            Some(icon::SPLIT),
            if self.looks.held.is_some() {
                "Before"
            } else {
                "Hold to compare"
            },
        );
        let down = a.is_pointer_button_down_on();
        if down && self.looks.held.is_none() {
            self.looks.held = Some(std::mem::replace(&mut doc.scene.environment, first));
            doc.revision += 1;
        } else if !down && let Some(now) = self.looks.held.take() {
            doc.scene.environment = now;
            doc.revision += 1;
        }
    }

    /// The name of the look, and keeping it under one.
    fn look_head(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) -> f32 {
        let c = self.colours;
        let now = self
            .looks
            .styles
            .iter()
            .find(|s| s.2 == doc.scene.environment)
            .map(|s| s.0.clone());
        let y = r.top() + 32.0;
        if let Some(name) = &mut self.looks.name {
            let q = Rect::from_min_max(
                pos2(r.left() + 12.0, y - 19.0),
                pos2(r.right() - 96.0, y + 19.0),
            );
            let a = w::field(ui, &c, q, name, "Name of this look", None);
            let (ok, _) = look::pill(
                ui,
                &c,
                pos2(r.right() - 12.0, y - 19.0),
                true,
                38.0,
                Kind::Hot,
                None,
                "Keep",
            );
            if ok.clicked() || a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let name = crate::surface::tidy_name(name.trim());
                actions.push(Action::Note(
                    match doc.save_graphics_style(&name, "My own look") {
                        Ok(()) => format!("The look {name} is yours now. It is in the strip below"),
                        Err(e) => e,
                    },
                ));
                (self.looks.name, self.looks.read) = (None, -9.0);
            } else if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.looks.name = None;
            }
        } else {
            let p = ui.painter();
            look::text(
                p,
                pos2(r.left() + 18.0, y),
                Align2::LEFT_CENTER,
                &now.as_deref().map_or("Your own look".into(), spoken),
                18.0,
                600.0,
                c.ink,
            );
            if now.is_none() {
                let (a, _) = look::pill(
                    ui,
                    &c,
                    pos2(r.right() - 12.0, y - 18.0),
                    true,
                    36.0,
                    Kind::Main,
                    None,
                    "Keep it",
                );
                if a.on_hover_text("Save these settings as a look for other scenes")
                    .clicked()
                {
                    self.looks.name = Some("my-look".into());
                }
            }
        }
        let q = Rect::from_min_size(
            pos2(r.left() + 12.0, y + 28.0),
            vec2(r.width() - 24.0, 36.0),
        );
        w::field(
            ui,
            &c,
            q,
            &mut self.looks.find,
            "Find a setting, such as rain",
            Some(icon::SEARCH),
        );
        q.bottom() + 10.0
    }

    fn strip(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let place = r.shrink2(vec2(12.0, 12.0));
        let mut chosen = None;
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
                .id_salt("strip")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let step = 158.0;
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(
                            self.looks.styles.len() as f32 * step - 10.0,
                            place.height() - 6.0,
                        ),
                        Sense::hover(),
                    );
                    let all = &self.looks.styles;
                    for (i, (name, about, e)) in all.iter().enumerate() {
                        let q = Rect::from_min_size(
                            whole.min + vec2(i as f32 * step, 0.0),
                            vec2(148.0, whole.height()),
                        );
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let picture = LOOKS
                            .iter()
                            .map(|l| l.0)
                            .chain(["red-moor", "summer-road"])
                            .find(|l| {
                                *l == if name == "anime-2d" {
                                    "summer-road"
                                } else {
                                    name
                                }
                            })
                            .and_then(|n| look::theme_picture(ui.ctx(), n));
                        let a = w::card(
                            ui,
                            &c,
                            q,
                            &spoken(name),
                            picture,
                            icon::LOOK,
                            *e == doc.scene.environment,
                            Sense::click(),
                        );
                        if picture.is_none() {
                            swatch(ui, Rect::from_min_max(q.min, q.max - vec2(0.0, 24.0)), e);
                        }
                        if a.on_hover_text(about).clicked() {
                            chosen = Some(e.clone());
                        }
                    }
                });
        });
        if let Some(e) = chosen {
            doc.commit();
            doc.edit_environment(e);
            doc.commit();
        }
    }

    fn look_settings(&mut self, ui: &mut Ui, e: &mut Environment) {
        let c = self.colours;
        let words = self.looks.find.trim().to_lowercase();
        let usual = self
            .looks
            .first
            .as_ref()
            .map(|f| f.1.clone())
            .unwrap_or_default();
        let mut usual_all = usual.clone();
        let usual: Vec<Option<f32>> = usual_all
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
        if words.is_empty() {
            sun(ui, &c, e);
        }
        let mut settings: Vec<_> = e.all().into_iter().zip(usual).collect();
        let mut found = false;
        while let Some(group) = settings.first().map(|s| s.0.group) {
            let rest = settings.split_off(
                settings
                    .iter()
                    .position(|s| s.0.group != group)
                    .unwrap_or(settings.len()),
            );
            let these: Vec<_> = settings
                .into_iter()
                .filter(|(s, _)| {
                    words.is_empty()
                        || s.name.replace('_', " ").contains(&words)
                        || s.about.to_lowercase().contains(&words)
                })
                .collect();
            settings = rest;
            if these.is_empty() {
                continue;
            }
            found = true;
            let add = |ui: &mut Ui| {
                for (s, usual) in these {
                    let name = spoken(s.name);
                    match s.knob {
                        Knob::Number(v, range) => {
                            w::slider(ui, &c, &name, s.about, v, range, "", usual)
                        }
                        Knob::Colour(v) => w::color(ui, &c, &name, s.about, v),
                        Knob::Switch(v) => w::switch(ui, &c, &name, s.about, v),
                        Knob::Curve(v) => w::choice(
                            ui,
                            &c,
                            "Tone: how bright light turns into colours",
                            v,
                            &Tone::ALL.map(|t| (t, t.label())),
                        ),
                    };
                }
            };
            if words.is_empty() {
                w::section(
                    ui,
                    &c,
                    &spoken(group),
                    group_icon(group),
                    group == "sky and sun",
                    add,
                );
            } else {
                w::label(ui, &c, &spoken(group));
                add(ui);
            }
        }
        if !found {
            w::about(
                ui,
                &c,
                "There is no setting about that. Ask AI for it in your own words.",
            );
        }
    }
}

/// A look without a picture shows its own colours.
fn swatch(ui: &Ui, r: Rect, e: &Environment) {
    let p = ui.painter();
    p.rect_filled(r, look::round(16.0), w::paint(e.sky_horizon));
    p.rect_filled(
        Rect::from_min_max(r.min, pos2(r.right(), r.center().y)),
        egui::CornerRadius {
            nw: 16,
            ne: 16,
            sw: 0,
            se: 0,
        },
        w::paint(e.sky_top),
    );
    p.circle_filled(
        r.center() + vec2(r.width() * 0.2, 0.0),
        13.0,
        w::paint(e.sun_color),
    );
}

/// The sky from above to pull the sun around in: the edge is the horizon, the middle is straight up.
fn sun(ui: &mut Ui, c: &w::Palette, e: &mut Environment) {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 154.0), Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(r, look::round(18.0), c.fill);
    let (at, far) = (pos2(r.left() + 80.0, r.center().y), 62.0);
    // From the colour overhead to that of the horizon.
    for i in (0..24).rev() {
        let t = i as f32 / 23.0;
        p.circle_filled(
            at,
            far * (0.04 + 0.96 * t),
            look::mix(w::paint(e.sky_top), w::paint(e.sky_horizon), t * t),
        );
    }
    p.circle_stroke(at, far, Stroke::new(1.5, c.dots));
    for k in [1.0f32, 2.0] {
        p.circle_stroke(
            at,
            far * k / 3.0,
            Stroke::new(1.0, Color32::from_white_alpha(50)),
        );
    }
    if let Some(m) = a
        .interact_pointer_pos()
        .filter(|_| a.is_pointer_button_down_on())
    {
        let d = m - at;
        // Beyond the edge it sets.
        e.sun_height = (90.0 * (1.0 - d.length() / far)).clamp(-10.0, 90.0).round();
        if d.length() > 2.0 {
            e.sun_turn = (-d.x).atan2(-d.y).to_degrees().round();
        }
        if e.sun_strength == 0.0 {
            e.sun_strength = 4.0;
        }
    }
    let turn = e.sun_turn.to_radians();
    let s = at + vec2(-turn.sin(), -turn.cos()) * far * (1.0 - e.sun_height / 90.0).clamp(0.0, 1.1);
    let hot = a.hovered() || a.is_pointer_button_down_on();
    look::glow(p, s, 34.0, w::paint(e.sun_color), 0.6);
    p.circle(
        s,
        if hot { 11.0 } else { 9.0 },
        w::paint(e.sun_color),
        Stroke::new(3.0, Color32::WHITE),
    );
    p.rect_stroke(
        r,
        look::round(18.0),
        Stroke::new(1.0, Color32::TRANSPARENT),
        StrokeKind::Inside,
    );
    let x = at.x + far + 22.0;
    look::text(
        p,
        pos2(x, r.top() + 34.0),
        Align2::LEFT_CENTER,
        "Sun",
        17.0,
        600.0,
        c.ink,
    );
    let words = if e.sun_strength == 0.0 {
        "There is none. Pull here to add one.".to_string()
    } else {
        format!(
            "{}° high, towards {}",
            w::plain(e.sun_height, 0),
            compass(e.sun_turn)
        )
    };
    look::lines(
        p,
        pos2(x, r.top() + 50.0),
        Align2::LEFT_TOP,
        &words,
        13.5,
        450.0,
        c.muted,
        r.right() - x - 10.0,
    );
    a.on_hover_text(
        "Pull the sun across the sky. The middle is straight above you, the edge is the horizon",
    );
}

/// Yaw 0 is towards -Z, which is called north here.
fn compass(turn: f32) -> &'static str {
    [
        "north",
        "north-west",
        "west",
        "south-west",
        "south",
        "south-east",
        "east",
        "north-east",
    ][((turn.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

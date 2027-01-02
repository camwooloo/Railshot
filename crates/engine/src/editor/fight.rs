//! Enemies on the page for the scene: their settings, and how far they see, hear and walk, drawn on the ground of the view.

use super::view::{self, Lens};
use super::widgets::{self as w, Kind, icon, look, plain};
use super::{Editor, scene::chip};
use crate::doc::Doc;
use crate::foes::{self, number, patrol, set_patrol};
use crate::scene::{Object, Rgb, Shape};
use egui::{Align2, Color32, CursorIcon, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use glam::Vec3;
use serde_json::json;

#[derive(Clone, Copy, PartialEq)]
enum Waits {
    Stands,
    Wanders,
    Patrols,
}

/// Where somebody stands.
fn feet(o: &Object) -> Vec3 {
    o.pos() - Vec3::Y * o.size[1] * 0.5
}

/// A setting that is only written down while it isn't the usual one.
fn keep(o: &mut Object, name: &str, v: f32, usual: f32) {
    if (v - usual).abs() < 0.0005 {
        o.data.remove(name);
    } else {
        o.data
            .insert(name.into(), json!((v as f64 * 1000.0).round() / 1000.0));
    }
}

/// Lines on the ground, one after the other.
fn trail(paint: &Painter, lens: &Lens, points: impl Iterator<Item = Vec3>, stroke: Stroke) {
    let mut last = None;
    for p in points {
        if let Some(l) = last.and_then(|a| lens.line(a, p)) {
            paint.line_segment(l, stroke);
        }
        last = Some(p);
    }
}

impl Editor {
    /// Put an enemy into the scene, with all that a fight needs.
    pub(super) fn add_enemy(
        &mut self,
        doc: &mut Doc,
        kind: &foes::Kind,
        at: Option<Vec3>,
    ) -> Result<(), String> {
        self.add_model(doc, kind.model(), at)?;
        let Some(mut o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() else {
            return Ok(());
        };
        o.name = kind.label.into();
        foes::make(&mut o);
        o.data.insert("kind".into(), json!(kind.name));
        let (player, mut scripts) = (doc.scene.player.clone(), doc.scene.scripts.clone());
        foes::prepare(&mut scripts, &doc.scene.objects);
        doc.edit_live(o);
        doc.edit_rules(player, scripts);
        Ok(())
    }

    /// The settings of somebody who fights, or a button to make one of them.
    pub(super) fn fight(&mut self, ui: &mut Ui, doc: &mut Doc, o: &mut Object) {
        let c = self.colours;
        w::section(ui, &c, "Fights", icon::SHIELD, true, |ui| {
            if !foes::is(o) {
                w::about(
                    ui,
                    &c,
                    "Finds its way around walls, sees and hears, chases, takes cover and fights the player.",
                );
                if w::wide(ui, &c, "Make it an enemy", Some(icon::SHIELD), Kind::Main) {
                    foes::make(o);
                    let mut scripts = doc.scene.scripts.clone();
                    foes::prepare(&mut scripts, &doc.scene.objects);
                    doc.edit_rules(doc.scene.player.clone(), scripts);
                }
                return;
            }
            let old = foes::kind(o);
            let mut kind = old.name;
            if w::choice(
                ui,
                &c,
                "Kind",
                &mut kind,
                &foes::KINDS.each_ref().map(|k| (k.name, k.label)),
            ) {
                // Somebody with the look of their kind changes it along.
                let new = foes::KINDS.iter().find(|k| k.name == kind).unwrap_or(old);
                let at = feet(o);
                if o.model.as_ref() == Some(&old.model()) && self.need(doc, &new.model()).is_ok() {
                    if let Some(i) = doc.library.find(&new.model()) {
                        (o.model, o.size) =
                            (Some(new.model()), doc.library.models[i].1.size.to_array());
                        o.position[1] = at.y + o.size[1] * 0.5;
                    }
                    if o.name == old.label {
                        o.name = new.label.into();
                    }
                }
                o.data.insert("kind".into(), json!(kind));
            }
            let kind = foes::kind(o);
            w::about(ui, &c, kind.about);
            let mut friend = o.data.get("team").is_some_and(|t| t == "player");
            if w::choice(
                ui,
                &c,
                "Side",
                &mut friend,
                &[(false, "Enemy"), (true, "Friend")],
            ) {
                if friend {
                    o.data.insert("team".into(), json!("player"))
                } else {
                    o.data.remove("team")
                };
            }
            let mut slide = |ui: &mut Ui,
                             label: &str,
                             hint: &str,
                             name: &str,
                             range: (f32, f32),
                             unit: &str,
                             usual: f32| {
                let mut v = number(o, name, usual);
                if w::slider(ui, &c, label, hint, &mut v, range, unit, Some(usual)) {
                    keep(o, name, v, usual);
                }
            };
            slide(
                ui,
                "Skill",
                "0 is easy, 1 is hard. How fast it reacts, how well it aims, and how many attack at the same time",
                "skill",
                (0.0, 1.0),
                "",
                0.5,
            );
            slide(
                ui,
                "Health",
                "A blow of the player takes 20",
                "health",
                (10.0, 1000.0),
                "",
                kind.health,
            );
            slide(
                ui,
                "Damage",
                "What a hit takes from others who fight. The player loses a heart",
                "damage",
                (0.0, 200.0),
                "",
                kind.damage,
            );
            slide(
                ui,
                "Speed",
                "When it runs",
                "speed",
                (1.0, 12.0),
                " m/s",
                kind.speed,
            );
            slide(ui, "Sees", "How far", "sees", (1.0, 60.0), " m", 18.0);
            slide(
                ui,
                "Looks to the sides",
                "360 sees everything around it",
                "angle",
                (20.0, 360.0),
                "°",
                140.0,
            );
            slide(
                ui,
                "Hears",
                "Somebody who runs, also through walls",
                "hears",
                (0.0, 40.0),
                " m",
                9.0,
            );
            slide(
                ui,
                "Follows for",
                "Farther from its place than this it gives up",
                "leash",
                (5.0, 200.0),
                " m",
                45.0,
            );
            let mut cover = o.data.get("cover").is_none_or(|v| v != false);
            if w::switch(
                ui,
                &c,
                "Takes cover",
                "Casters hide between two throws",
                &mut cover,
            ) {
                if cover {
                    o.data.remove("cover")
                } else {
                    o.data.insert("cover".into(), json!(false))
                };
            }
            let mut stops = patrol(o);
            let was = if self.scene.route == Some(o.id) || !stops.is_empty() {
                Waits::Patrols
            } else if number(o, "roams", 0.0) > 0.0 {
                Waits::Wanders
            } else {
                Waits::Stands
            };
            let mut waits = was;
            if w::choice(
                ui,
                &c,
                "Until it notices somebody",
                &mut waits,
                &[
                    (Waits::Stands, "Stands"),
                    (Waits::Wanders, "Wanders"),
                    (Waits::Patrols, "Patrols"),
                ],
            ) && waits != was
            {
                o.data.remove("patrol");
                o.data.remove("roams");
                stops.clear();
                self.scene.route = None;
                match waits {
                    Waits::Stands => {}
                    Waits::Wanders => drop(o.data.insert("roams".into(), json!(6))),
                    Waits::Patrols => {
                        // It begins where it stands.
                        set_patrol(o, &[feet(o)]);
                        self.scene.route = Some(o.id);
                    }
                }
            }
            match waits {
                Waits::Stands => {}
                Waits::Wanders => {
                    let mut v = number(o, "roams", 6.0);
                    if w::slider(ui, &c, "How far", "", &mut v, (1.0, 40.0), " m", Some(6.0)) {
                        o.data.insert("roams".into(), json!(v));
                    }
                }
                Waits::Patrols => {
                    let on = self.scene.route == Some(o.id);
                    let words = match stops.len() {
                        _ if on => "Press on the ground in the view for each place. Pull one to move it, and right-click it to take it away.".to_string(),
                        0 | 1 => "It needs a second place to walk to.".to_string(),
                        n => format!("It walks along {n} places, and from the last one to the first."),
                    };
                    w::about(ui, &c, &words);
                    if w::wide(
                        ui,
                        &c,
                        if on { "Done" } else { "Add places" },
                        Some(if on { icon::CHECK } else { icon::PLUS }),
                        if on { Kind::Main } else { Kind::Plain },
                    ) {
                        self.scene.route = (!on).then_some(o.id);
                    }
                    let mut v = number(o, "waits", 1.5);
                    if w::slider(
                        ui,
                        &c,
                        "Waits at each",
                        "",
                        &mut v,
                        (0.0, 20.0),
                        " s",
                        Some(1.5),
                    ) {
                        keep(o, "waits", v, 1.5);
                    }
                }
            }
            let usual = Rgb::hex(if friend {
                0x7ad0ff
            } else if kind.name == "caster" {
                0xc07aff
            } else {
                0xff6a3a
            });
            let mut color = o
                .data
                .get("color")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            if w::maybe(ui, &c, "Colour of its light", "", &mut color, usual) {
                match color {
                    Some(v) => drop(o.data.insert("color".into(), json!(v))),
                    None => drop(o.data.remove("color")),
                }
            }
            if !doc.scene.scripts.iter().any(|s| s == "hero")
                && doc
                    .scene
                    .objects
                    .iter()
                    .all(|x| x.script.as_deref() != Some("hero"))
            {
                w::about(ui, &c, "The player has no way to hit back.");
                if chip(ui, &c, "Let the player fight", false) {
                    let mut scripts = doc.scene.scripts.clone();
                    foes::prepare(&mut scripts, &doc.scene.objects);
                    doc.edit_rules(doc.scene.player.clone(), scripts);
                }
            }
        });
    }

    /// Load a model before something uses it.
    fn need(&mut self, doc: &mut Doc, model: &str) -> Result<(), String> {
        let folder = doc.root.join("models");
        doc.assets_revision += std::rc::Rc::make_mut(&mut doc.library).need(&folder, model)? as u64;
        Ok(())
    }

    /// What the selected enemy sees and hears, and where it walks. Says whether the mouse is on one of its places.
    pub(super) fn senses(
        &mut self,
        ui: &mut Ui,
        paint: &Painter,
        lens: &Lens,
        doc: &mut Doc,
    ) -> bool {
        if self.scene.route.is_some() && self.scene.route != doc.selected {
            self.scene.route = None;
        }
        let Some(o) = doc
            .selected
            .and_then(|id| doc.scene.get(id))
            .filter(|o| foes::is(o))
            .cloned()
        else {
            return false;
        };
        let at = feet(&o) + Vec3::Y * 0.04;
        let front = o.quat()
            * if o.shape == Shape::Model {
                Vec3::Z
            } else {
                Vec3::NEG_Z
            };
        let ahead = front.x.atan2(front.z);
        let around = |a: f32, r: f32| at + Vec3::new(a.sin(), 0.0, a.cos()) * r;
        let (far, half) = (
            number(&o, "sees", 18.0),
            number(&o, "angle", 140.0).to_radians() * 0.5,
        );
        let yellow = Color32::from_rgb(255, 205, 70);
        // The field of view, as a fan with a few rays in it.
        let n = (half * 16.0).ceil().max(2.0) as i32;
        let angle = |i: i32| ahead + half * (i as f32 / n as f32 * 2.0 - 1.0);
        trail(
            paint,
            lens,
            (0..=n).map(|i| around(angle(i), far)),
            Stroke::new(2.5, yellow),
        );
        for i in (0..=n).step_by((n as usize / 6).max(1)) {
            if half < 3.1 || i > 0 {
                let edge = i == 0 || i == n;
                trail(
                    paint,
                    lens,
                    [at, around(angle(i), far)].into_iter(),
                    Stroke::new(
                        if edge { 2.5 } else { 1.0 },
                        yellow.gamma_multiply(if edge { 1.0 } else { 0.35 }),
                    ),
                );
            }
        }
        let ring = |r: f32, color: Color32| {
            for i in 0..36 {
                // In dashes, so that it isn't taken for the field of view.
                let a = i as f32 / 36.0 * std::f32::consts::TAU;
                trail(
                    paint,
                    lens,
                    [around(a, r), around(a + 0.1, r)].into_iter(),
                    Stroke::new(2.0, color),
                );
            }
        };
        let hears = number(&o, "hears", 9.0);
        if hears > 0.0 {
            ring(hears, Color32::from_rgb(120, 200, 255));
        }
        let stops = patrol(&o);
        if stops.is_empty() {
            let roams = number(&o, "roams", 0.0);
            if roams > 0.0 {
                ring(roams, look::ORANGE);
            }
            return false;
        }

        let up = Vec3::Y * 0.05;
        let closed = (stops.len() > 2).then(|| stops[0]);
        trail(
            paint,
            lens,
            stops.iter().copied().chain(closed).map(|p| p + up),
            Stroke::new(3.0, look::ORANGE),
        );
        let (mut busy, mut new) = (false, None);
        for (i, p) in stops.iter().enumerate() {
            let Some(q) = lens
                .point(*p + up)
                .filter(|q| lens.rect.shrink(6.0).contains(*q))
            else {
                continue;
            };
            let a = ui.interact(
                Rect::from_center_size(q, Vec2::splat(26.0)),
                ui.scope_id().with(("stop", o.id, i)),
                Sense::click_and_drag(),
            );
            busy |= a.hovered() || a.dragged();
            paint.circle(
                q,
                12.0,
                if a.hovered() || a.dragged() {
                    look::HOT
                } else {
                    look::ORANGE
                },
                Stroke::new(2.0, Color32::WHITE),
            );
            look::text(
                paint,
                q,
                Align2::CENTER_CENTER,
                &plain(i as f32 + 1.0, 0),
                13.0,
                650.0,
                Color32::WHITE,
            );
            if a.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if a.dragged()
                && let Some(to) = a.interact_pointer_pos()
            {
                // Along the floor that it is on.
                let ray = lens.ray(to);
                let t = (p.y - ray.from.y) / ray.dir.y;
                if t.is_finite() && t > 0.0 && t < 200.0 {
                    let mut all = stops.clone();
                    all[i] = ray.from + ray.dir * t;
                    new = Some(all);
                }
            }
            if a.secondary_clicked() {
                let mut all = stops.clone();
                all.remove(i);
                new = Some(all);
            }
        }
        if let Some(all) = new {
            let mut o = o;
            set_patrol(&mut o, &all);
            doc.edit_live(o);
        }
        busy
    }

    /// A press on the ground while places are added. Says whether it was one.
    pub(super) fn add_stop(&mut self, doc: &mut Doc, lens: &Lens, p: Pos2) -> bool {
        let Some(mut o) = self.scene.route.and_then(|id| doc.scene.get(id)).cloned() else {
            return false;
        };
        let mut stops = patrol(&o);
        stops.push(view::ground(doc, &lens.ray(p)));
        set_patrol(&mut o, &stops);
        doc.edit_live(o);
        true
    }
}

//! Everything about the chosen part, or about the whole screen while nothing is chosen.

use super::super::Editor;
use super::super::widgets::{self as w, Palette, icon, look};
use super::kind_icon;
use crate::doc::Doc;
use crate::menu::theme::{self, Skin};
use crate::menu::{
    self, Align, Anchor, Do, Element, Enter, Fit, Flow, Kind, Moves, Paint, Role, Screen, Shape,
    Stretch, Style, paint,
};
use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde_json::{Value, json};

impl Editor {
    pub(super) fn props(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let s = doc.menu_desk.sheet.clone();
        let one = self.menus.chosen.last().and_then(|id| s.get(id)).cloned();
        let mut top = r.top() + 12.0;
        if let Some(why) = &self.menus.problem {
            let g = look::galley(ui.painter(), why, 13.0, 500.0, w::RED, r.width() - 44.0);
            let q = Rect::from_min_size(
                pos2(r.left() + 12.0, top),
                vec2(r.width() - 24.0, g.size().y + 16.0),
            );
            ui.painter()
                .rect_filled(q, look::round(12.0), w::RED.gamma_multiply(0.12));
            ui.painter().galley(q.min + vec2(10.0, 8.0), g, w::RED);
            top = q.bottom() + 8.0;
        }
        let list = Rect::from_min_max(pos2(r.left() + 12.0, top), r.max - Vec2::splat(10.0));
        match one {
            Some(old) => {
                let mut e = old.clone();
                let many = self.menus.chosen.len();
                let mut parent = None;
                w::column(ui, "part", list, |ui| {
                    ui.push_id(&old.id, |ui| {
                        self.part_head(ui, &mut e, many, doc);
                        part(ui, &c, &mut e, &s, doc, &mut self.menus.write, &mut parent);
                        if e.kind == Kind::Badge
                            && menu::badge::load(&doc.badge_desk.folder, &e.picture).is_ok()
                            && w::wide(
                                ui,
                                &c,
                                "Change this badge",
                                Some(super::BADGE),
                                w::Kind::Plain,
                            )
                        {
                            self.menus.wish = Some(super::Go::Badge(e.picture.clone()));
                        }
                    });
                });
                if e != old {
                    self.keep_part(doc, &old, e);
                }
            }
            None => {
                let mut new = (*s).clone();
                w::column(ui, "whole", list, |ui| {
                    whole(ui, &c, &mut new, doc);
                    self.in_scene(ui, doc);
                });
                if new != *s {
                    self.change(doc, |s| *s = new);
                }
            }
        }
        self.menus.write = false;
    }

    /// The name of the part and what can be done with all of it.
    fn part_head(&mut self, ui: &mut Ui, e: &mut Element, many: usize, doc: &mut Doc) {
        let c = self.colours;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        let tile = Rect::from_min_size(r.min, Vec2::splat(38.0));
        look::tile(ui.painter(), &c, tile, kind_icon(e.kind), look::HOT);
        if many > 1 {
            look::text(
                ui.painter(),
                pos2(tile.right() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                &format!("{many} parts"),
                17.0,
                600.0,
                c.ink,
            );
        } else {
            let q = Rect::from_min_max(
                pos2(tile.right() + 8.0, r.top() + 1.0),
                pos2(r.right() - 84.0, r.top() + 37.0),
            );
            words_at(ui, &c, q, "Name of this part", &mut e.id);
        }
        if w::tool(
            ui,
            &c,
            pos2(r.right() - 58.0, r.top() + 19.0),
            "Another one like it",
            "Ctrl D",
            icon::COPY,
            false,
        ) {
            let all = self.with_insides(doc);
            self.put_copies(doc, all);
        }
        if w::tool(
            ui,
            &c,
            pos2(r.right() - 18.0, r.top() + 19.0),
            "Take it away",
            "Delete",
            icon::TRASH,
            false,
        ) {
            self.remove_parts(doc);
        }
        if many > 1 {
            w::about(ui, &c, "What you change here changes in all of them.");
        }
    }

    /// Write back what was changed, to all chosen parts when there are several.
    fn keep_part(&mut self, doc: &mut Doc, old: &Element, new: Element) {
        let renamed = new.id != old.id;
        let others: Vec<String> = self
            .menus
            .chosen
            .iter()
            .filter(|c| **c != old.id)
            .cloned()
            .collect();
        let (a, b) = (json!(old), json!(new));
        let id = old.id.clone();
        let fresh = new.id.clone();
        self.change(doc, |s| {
            let Some(i) = s.at(&id) else { return };
            s.elements[i] = new;
            if renamed {
                s.elements
                    .iter_mut()
                    .filter(|e| e.parent == id)
                    .for_each(|e| e.parent = fresh.clone());
            }
            for o in others {
                let Some(i) = s.at(&o) else { continue };
                let Value::Object(mut all) = json!(s.elements[i]) else {
                    continue;
                };
                let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
                    continue;
                };
                for k in a.keys().chain(b.keys()).filter(|k| {
                    a.get(*k) != b.get(*k) && !["id", "in", "kind"].contains(&k.as_str())
                }) {
                    match b.get(k) {
                        Some(v) => all.insert(k.clone(), v.clone()),
                        None => all.remove(k),
                    };
                }
                if let Ok(e) = serde_json::from_value(Value::Object(all)) {
                    s.elements[i] = e;
                }
            }
        });
        if renamed && self.menus.problem.is_none() {
            self.menus
                .chosen
                .iter_mut()
                .filter(|c| **c == old.id)
                .for_each(|c| *c = fresh.clone());
        }
    }

    /// When the open scene shows this screen.
    fn in_scene(&mut self, ui: &mut Ui, doc: &mut Doc) {
        let c = self.colours;
        let name = doc.menu_desk.name.clone();
        let is_menu = doc.menu_desk.sheet.menu;
        let mut m = doc.scene.menus.clone();
        w::section(ui, &c, "In the open scene", icon::SCENE, true, |ui| {
            let (mut start, mut escape) = (m.show.contains(&name), m.pause == name);
            if w::switch(
                ui,
                &c,
                "There from the start",
                "For displays, and for a title screen",
                &mut start,
            ) {
                if start {
                    m.show.push(name.clone())
                } else {
                    m.show.retain(|n| *n != name)
                }
            }
            if is_menu
                && w::switch(
                    ui,
                    &c,
                    "Opens with Escape",
                    "Also with Start on a gamepad. One menu of a scene does",
                    &mut escape,
                )
            {
                m.pause = if escape {
                    name.clone()
                } else if name == "pause" {
                    "none".into()
                } else {
                    "pause".into()
                };
            }
            let all: Vec<(String, String)> = theme::ALL
                .iter()
                .map(|t| (w::spoken(t.name), t.about.to_string()))
                .collect();
            if let Some(i) = w::list(
                ui,
                &c,
                "Theme of all",
                "For every screen of this scene that doesn't choose its own",
                &w::spoken(&m.theme),
                &all,
            ) {
                m.theme = theme::ALL[i].name.into();
            }
            w::about(
                ui,
                &c,
                "These belong to the scene. Save it too, on its own page.",
            );
        });
        self.edit_scene_menus(doc, |now| *now = m);
    }
}

/// The screen itself.
fn whole(ui: &mut Ui, c: &Palette, s: &mut Screen, doc: &Doc) {
    w::title(ui, c, if s.menu { "This menu" } else { "This display" });
    let mut kind = s.menu;
    if w::choice(ui, c, "", &mut kind, &[(true, "Menu"), (false, "Display")]) {
        (s.menu, s.pauses) = (kind, kind);
    }
    w::about(
        ui,
        c,
        if s.menu {
            "It takes the mouse, the keys and the gamepad while it is open."
        } else {
            "It lies over the game, which goes on."
        },
    );
    words(ui, c, "What it is for", "", &mut s.about);
    if s.menu {
        w::switch(
            ui,
            c,
            "The game waits",
            "It stands still while this is open",
            &mut s.pauses,
        );
    }
    w::switch(
        ui,
        c,
        "Hide displays",
        "Health bars and the like are away while it is open",
        &mut s.alone,
    );

    w::section(ui, c, "Theme", icon::LOOK, true, |ui| {
        themes(ui, c, s, &doc.scene.menus.theme);
        w::label(ui, c, "Own colours");
        let skin = Skin::of(s, &doc.scene.menus.theme);
        for (role, name) in Role::ALL {
            let mut v = s.colors.get(name).copied();
            if w::maybe(ui, c, role_name(role), "", &mut v, skin.role(role)) {
                match v {
                    Some(v) => drop(s.colors.insert(name.into(), v)),
                    None => drop(s.colors.remove(name)),
                }
            }
        }
    });
    let skin = Skin::of(s, &doc.scene.menus.theme);
    w::section(ui, c, "Behind it", icon::SCENE, true, |ui| {
        paint_line(
            ui,
            c,
            &skin,
            "Colour",
            "Over the game, which shows through",
            &mut s.behind,
            None,
        );
        if s.behind.is_some() {
            paint_line(
                ui,
                c,
                &skin,
                "To, at the bottom",
                "",
                &mut s.behind_to,
                None,
            );
        }
        picture(ui, c, "Picture", &mut s.picture, doc, false);
    });
    w::section(ui, c, "How it opens", icon::SPARK, false, |ui| {
        w::choice(ui, c, "", &mut s.enter, Enter::ALL);
        w::slider(
            ui,
            c,
            "Takes",
            "",
            &mut s.seconds,
            (0.0, 2.0),
            " s",
            Some(0.25),
        );
        if s.menu {
            let mut stays = s.back.as_ref().is_some_and(Vec::is_empty);
            if w::switch(
                ui,
                c,
                "Must be answered",
                "Escape doesn't close it",
                &mut stays,
            ) {
                s.back = stays.then(Vec::new);
            }
        }
    });
    w::section(ui, c, "Values at first", icon::SCRIPT, false, |ui| {
        w::about(
            ui,
            c,
            "What {words} and bars show in a game until a script sets them with menu.set.",
        );
        value_list(ui, c, &mut s.values);
    });
    w::section(ui, c, "Examples", icon::EYE, false, |ui| {
        w::about(ui, c, "Only seen here and in pictures, never in a game.");
        value_list(ui, c, &mut s.examples);
    });
}

fn value_list(ui: &mut Ui, c: &Palette, values: &mut serde_json::Map<String, Value>) {
    let mut gone = None;
    let mut all: Vec<(String, Value)> = values.clone().into_iter().collect();
    for (i, (k, v)) in all.iter_mut().enumerate() {
        ui.push_id(("value", i), |ui| {
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
            let middle = r.left() + r.width() * 0.42;
            words_at(
                ui,
                c,
                Rect::from_min_max(r.min, pos2(middle - 4.0, r.bottom())),
                "name",
                k,
            );
            let mut t = if let Value::String(s) = &*v {
                s.clone()
            } else {
                v.to_string()
            };
            if words_at(
                ui,
                c,
                Rect::from_min_max(pos2(middle, r.top()), pos2(r.right() - 34.0, r.bottom())),
                "value",
                &mut t,
            ) {
                *v = serde_json::from_str(&t).unwrap_or(Value::String(t));
            }
            let q = Rect::from_center_size(pos2(r.right() - 15.0, r.center().y), Vec2::splat(28.0));
            let a = look::tap(ui, "Take this value away", q);
            look::icon(ui.painter(), icon::CLOSE, q.center(), 12.0, 2.2, c.muted);
            if a.clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        all.remove(i);
    }
    if w::wide(ui, c, "Add a value", Some(icon::PLUS), look::Kind::Plain) {
        let name = (1..)
            .map(|n| format!("value{n}"))
            .find(|n| !all.iter().any(|a| a.0 == *n))
            .unwrap_or_default();
        all.push((name, json!(1)));
    }
    let new: serde_json::Map<String, Value> = all.into_iter().collect();
    if new != *values {
        *values = new;
    }
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Ink => "Words",
        Role::Muted => "Quiet words",
        Role::Panel => "Panels",
        Role::Field => "Fields",
        Role::Line => "Lines",
        Role::Accent => "Accent",
        Role::OnAccent => "Words on it",
        Role::Good => "Good",
        Role::Bad => "Bad",
        Role::Back => "Behind all",
    }
}

/// All themes as small cards in their own colours and letters.
fn themes(ui: &mut Ui, c: &Palette, s: &mut Screen, usual: &str) {
    let gap = 6.0;
    let wide = (ui.available_width() - 4.0 - 2.0 * gap) / 3.0;
    let names: Vec<&str> = std::iter::once("")
        .chain(theme::ALL.iter().map(|t| t.name))
        .collect();
    let (whole, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), names.len().div_ceil(3) as f32 * 62.0),
        Sense::hover(),
    );
    for (i, name) in names.iter().enumerate() {
        let q = Rect::from_min_size(
            whole.min + vec2((i % 3) as f32 * (wide + gap), (i / 3) as f32 * 62.0),
            vec2(wide, 56.0),
        );
        let t = theme::find(if name.is_empty() { usual } else { name }).unwrap_or(&theme::ALL[0]);
        let skin = Skin::of(&Screen::default(), t.name);
        let words = if name.is_empty() {
            "Scene's".to_string()
        } else {
            w::spoken(name)
        };
        let a = look::tap(ui, &format!("Theme {words}"), q);
        let p = ui.painter();
        p.rect_filled(q, look::round(12.0), w::paint(skin.role(Role::Panel)));
        p.rect_filled(
            Rect::from_min_size(
                q.left_bottom() + vec2(10.0, -13.0),
                vec2(q.width() * 0.45, 4.0),
            ),
            2.0,
            w::paint(skin.role(Role::Accent)),
        );
        for (k, r) in [Role::Good, Role::Bad].into_iter().enumerate() {
            p.circle_filled(
                q.right_bottom() + vec2(-12.0 - k as f32 * 11.0, -11.0),
                3.5,
                w::paint(skin.role(r)),
            );
        }
        let j = egui::text::LayoutJob::simple_singleline(
            words.clone(),
            egui::FontId::new(14.0 * t.scale.min(1.15), paint::own_family(t.title)),
            w::paint(skin.role(Role::Ink)),
        );
        let g = p.layout_job(j);
        p.with_clip_rect(q).galley(
            pos2(q.left() + 10.0, q.top() + 20.0 - g.size().y * 0.5),
            g,
            Color32::WHITE,
        );
        let on = s.theme == *name;
        if on || a.hovered() {
            p.rect_stroke(
                q,
                look::round(12.0),
                Stroke::new(3.0, look::ORANGE.gamma_multiply(if on { 1.0 } else { 0.5 })),
                StrokeKind::Inside,
            );
        } else {
            p.rect_stroke(
                q,
                look::round(12.0),
                Stroke::new(1.0, c.ink.gamma_multiply(0.12)),
                StrokeKind::Inside,
            );
        }
        if a.on_hover_text(t.about).clicked() {
            s.theme = name.to_string();
        }
    }
}

/// One part.
fn part(
    ui: &mut Ui,
    c: &Palette,
    e: &mut Element,
    s: &Screen,
    doc: &Doc,
    write: &mut bool,
    _: &mut Option<String>,
) {
    let skin = Skin::of(s, &doc.scene.menus.theme);
    let t = skin.theme;
    let has_words = matches!(
        e.kind,
        Kind::Text
            | Kind::Button
            | Kind::Bar
            | Kind::Ring
            | Kind::Slider
            | Kind::Switch
            | Kind::Choice
            | Kind::Input
            | Kind::Key
    );
    if has_words {
        many_words(
            ui,
            c,
            if e.kind == Kind::Input {
                "Hint while it is empty"
            } else {
                "Words"
            },
            &mut e.text,
            std::mem::take(write),
        );
    }
    match e.kind {
        Kind::Bar | Kind::Ring | Kind::Slider | Kind::Switch | Kind::Choice | Kind::Input => {
            value(ui, c, e, s)
        }
        Kind::Key => {
            words(
                ui,
                c,
                "Action",
                "The action of the game whose key it shows, such as use or jump",
                &mut e.action,
            );
        }
        _ => {}
    }
    if matches!(
        e.kind,
        Kind::Picture | Kind::Button | Kind::Bar | Kind::Ring
    ) {
        picture(
            ui,
            c,
            if e.kind == Kind::Bar {
                "Made of"
            } else {
                "Picture"
            },
            &mut e.picture,
            doc,
            true,
        );
        if e.kind == Kind::Picture && !e.picture.starts_with("icon:") {
            w::choice(ui, c, "", &mut e.fit, Fit::ALL);
        }
    }
    if e.kind == Kind::Badge {
        let all: Vec<(String, String)> = menu::badge::names(&doc.badge_desk.folder)
            .into_iter()
            .map(|n| (w::spoken(&n), String::new()))
            .collect();
        if let Some(i) = w::list(
            ui,
            c,
            "Badge",
            "Make more of them under Badges, at the top",
            &w::spoken(&e.picture),
            &all,
        ) {
            e.picture = menu::badge::names(&doc.badge_desk.folder)[i].clone();
        }
        words(
            ui,
            c,
            "Name",
            "The same by its name. \"rank-{rank}\" shows the one for a value, and plays it when that changes",
            &mut e.picture,
        );
        w::choice(ui, c, "Plays", &mut e.play, menu::Plays::ALL);
        words(
            ui,
            c,
            "Plays again with",
            "The name of a value. The badge plays whenever it changes, such as level",
            &mut e.value,
        );
    }
    if e.pressable() || e.kind == Kind::Button {
        actions(ui, c, e, doc);
    }

    w::section(ui, c, "Place and size", icon::MOVE, true, |ui| {
        place(ui, c, e, s)
    });
    if matches!(e.kind, Kind::Box | Kind::Button) {
        w::section(
            ui,
            c,
            "What lies in it",
            icon::BLOCKS,
            e.kind == Kind::Box,
            |ui| inside(ui, c, e, s),
        );
    }
    w::section(ui, c, "Look", icon::LOOK, true, |ui| {
        if matches!(e.kind, Kind::Box | Kind::Button) {
            let all: Vec<(Style, &str)> = if e.kind == Kind::Box {
                vec![
                    (Style::Plain, "None"),
                    (Style::Main, "Panel"),
                    (Style::Quiet, "Field"),
                ]
            } else {
                Style::ALL.to_vec()
            };
            w::choice(ui, c, "", &mut e.style, &all);
        }
        if e.kind != Kind::Box {
            paint_line(
                ui,
                c,
                &skin,
                if has_words { "Words" } else { "Colour" },
                "",
                &mut e.color,
                None,
            );
        }
        if e.kind != Kind::Text {
            paint_line(ui, c, &skin, "Fill", "", &mut e.fill, None);
            if e.fill.is_some() || e.kind == Kind::Bar {
                paint_line(
                    ui,
                    c,
                    &skin,
                    "Fade to",
                    "The fill changes to this colour",
                    &mut e.fade_to,
                    None,
                );
                if e.fade_to.is_some() {
                    w::slider(
                        ui,
                        c,
                        "Turned",
                        "",
                        &mut e.turn,
                        (0.0, 360.0),
                        "°",
                        Some(0.0),
                    );
                }
            }
            paint_line(ui, c, &skin, "Line", "", &mut e.line, None);
            if e.line.is_some() || e.line_width.is_some() {
                maybe_number(
                    ui,
                    c,
                    "Line width",
                    &mut e.line_width,
                    t.line_width,
                    (0.0, 12.0),
                );
            }
            let now = e.shape.map_or("As the theme".to_string(), |s| {
                Shape::ALL[s as usize].1.to_string()
            });
            let all: Vec<(String, String)> = std::iter::once("As the theme")
                .chain(Shape::ALL.iter().map(|s| s.1))
                .map(|n| (n.to_string(), String::new()))
                .collect();
            if let Some(i) = w::list(ui, c, "Shape", "", &now, &all) {
                e.shape = i.checked_sub(1).map(|i| Shape::ALL[i].0);
            }
            maybe_number(ui, c, "Corners", &mut e.corner, t.corner, (0.0, 80.0));
            maybe_number(ui, c, "Shadow", &mut e.shadow, 0.0, (0.0, 60.0));
        }
        maybe_number(ui, c, "Glow", &mut e.glow, 0.0, (0.0, 60.0));
        w::slider(
            ui,
            c,
            "Solid",
            "",
            &mut e.opacity,
            (0.0, 1.0),
            "",
            Some(1.0),
        );
        let (now, all) = named(Moves::ALL, e.moves);
        if let Some(i) = w::list(
            ui,
            c,
            "Moves",
            "What it does by itself. Best for one thing on a screen",
            &now,
            &all,
        ) {
            e.moves = Moves::ALL[i].0;
        }
    });
    if has_words {
        w::section(
            ui,
            c,
            "Letters",
            kind_icon(Kind::Text),
            e.kind == Kind::Text,
            |ui| {
                let usual = paint::usual_size(&Element {
                    size: None,
                    ..e.clone()
                });
                maybe_number(ui, c, "Size", &mut e.size, usual, (10.0, 240.0));
                maybe_number(ui, c, "Weight", &mut e.weight, t.weight, (300.0, 800.0));
                let mut fonts = vec![
                    ("".to_string(), "As the theme".to_string()),
                    ("title".into(), "The theme's title letters".into()),
                ];
                fonts.extend(
                    paint::FONTS
                        .iter()
                        .map(|f| (f.0.to_string(), f.1.to_string())),
                );
                fonts.extend(
                    doc.names("fonts", &["ttf", "otf"])
                        .into_iter()
                        .map(|n| (n.clone(), w::spoken(&n))),
                );
                let now = e.font.clone().unwrap_or_default();
                let shown = fonts
                    .iter()
                    .find(|f| f.0 == now)
                    .map_or(now.clone(), |f| f.1.clone());
                let all: Vec<(String, String)> =
                    fonts.iter().map(|f| (f.1.clone(), String::new())).collect();
                if let Some(i) = w::list(
                    ui,
                    c,
                    "Font",
                    "Put .ttf or .otf files into the project's fonts folder for your own",
                    &shown,
                    &all,
                ) {
                    e.font = Some(fonts[i].0.clone()).filter(|f| !f.is_empty());
                }
                let mut align = e.align.unwrap_or(if e.kind == Kind::Button {
                    Align::Center
                } else {
                    Align::Left
                });
                if w::choice(ui, c, "", &mut align, Align::ALL) {
                    e.align = Some(align);
                }
                w::switch(
                    ui,
                    c,
                    "On several lines",
                    "It breaks where it gets too wide",
                    &mut e.wrap,
                );
                maybe_number(ui, c, "Dark edge", &mut e.outline, 0.0, (0.0, 10.0));
            },
        );
    }
    w::section(
        ui,
        c,
        "When it is there",
        icon::EYE,
        !e.only.is_empty() || !e.needs.is_empty(),
        |ui| {
            words(
                ui,
                c,
                "Only if",
                "Such as has_key, !has_key, health < 30 or mode = fight",
                &mut e.only,
            );
            if e.pressable() {
                words(
                    ui,
                    c,
                    "Needs",
                    "Pale and not to be pressed unless this is true, such as coins >= price",
                    &mut e.needs,
                );
            }
            w::switch(ui, c, "Shown", "", &mut e.visible);
        },
    );
}

fn named<T: Copy + PartialEq>(all: &[(T, &str)], now: T) -> (String, Vec<(String, String)>) {
    (
        all.iter()
            .find(|a| a.0 == now)
            .map_or("", |a| a.1)
            .to_string(),
        all.iter()
            .map(|a| (a.1.to_string(), String::new()))
            .collect(),
    )
}

/// The value it shows or changes.
fn value(ui: &mut Ui, c: &Palette, e: &mut Element, s: &Screen) {
    let mut all: Vec<(String, String)> = s
        .example_values()
        .iter()
        .map(|(k, v)| (k.clone(), v.to_string().chars().take(60).collect()))
        .collect();
    for (n, about) in [
        ("volume", "How loud"),
        ("music_volume", "How loud music is"),
        ("quality", "low to ultra"),
        ("upscale", "Draw smaller and scale up"),
        ("full_screen", "Yes or no"),
        ("mouse_speed", "How fast the mouse turns"),
        ("stick_speed", "How fast the stick turns"),
        ("invert_look", "Yes or no"),
        ("rumble", "Yes or no"),
    ] {
        all.push((format!("setting:{n}"), about.into()));
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    side(
        ui,
        c,
        r,
        "Value",
        "The name that scripts set with menu.set. Those with setting: are the player's settings, which work by themselves",
    );
    let q = Rect::from_min_max(
        pos2(r.left() + 84.0, r.top()),
        pos2(r.right() - 40.0, r.bottom()),
    );
    words_at(ui, c, q, "health", &mut e.value);
    let b = Rect::from_min_max(pos2(q.right() + 4.0, r.top()), r.max);
    if let Some(i) = w::list_at(ui, c, b, "value", "", &all) {
        e.value = all[i].0.clone();
    }
    if matches!(e.kind, Kind::Bar | Kind::Ring | Kind::Slider) {
        words(
            ui,
            c,
            if e.kind == Kind::Slider {
                "Highest"
            } else {
                "Full at"
            },
            "A number, or the name of a value",
            &mut e.max,
        );
    }
    match e.kind {
        Kind::Slider => {
            w::amount(
                ui,
                c,
                "Lowest",
                "",
                &mut e.min,
                0.01,
                (-10000.0, 10000.0),
                "",
            );
            w::amount(
                ui,
                c,
                "Step",
                "0 for any value between",
                &mut e.step,
                0.01,
                (0.0, 1000.0),
                "",
            );
        }
        Kind::Bar => {
            let mut n = e.parts as f32;
            if w::slider(
                ui,
                c,
                "Pieces",
                "Cut into so many, such as hearts. 0 for one whole bar",
                &mut n,
                (0.0, 20.0),
                "",
                Some(0.0),
            ) {
                e.parts = n.round() as u32;
            }
        }
        Kind::Choice => {
            let mut t = e.options.join(", ");
            if words(
                ui,
                c,
                "Choices",
                "With commas between. easy=Easy shows Easy and sets easy",
                &mut t,
            ) {
                e.options = t
                    .split(',')
                    .map(|o| o.trim().to_string())
                    .filter(|o| !o.is_empty())
                    .collect();
            }
        }
        Kind::Input => {
            words(ui, c, "Letters", "How many fit in at most", &mut e.max);
        }
        _ => {}
    }
}

/// What a press does, one line for each.
fn actions(ui: &mut Ui, c: &Palette, e: &mut Element, doc: &Doc) {
    w::section(ui, c, "When it is pressed", icon::PLAY, true, |ui| {
        let words_all: Vec<(String, String)> = Do::ALL
            .iter()
            .map(|a| (a.1.to_string(), a.2.to_string()))
            .collect();
        let mut gone = None;
        for (i, d) in e.does.iter_mut().enumerate() {
            ui.push_id(("do", i), |ui| {
                let now = Do::ALL
                    .iter()
                    .find(|a| a.0 == d.word())
                    .copied()
                    .unwrap_or(Do::ALL[0]);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
                if let Some(k) = w::list_at(
                    ui,
                    c,
                    Rect::from_min_max(r.min, pos2(r.right() - 34.0, r.bottom())),
                    "what it does",
                    now.1,
                    &words_all,
                ) {
                    *d = first_of(Do::ALL[k].0, doc);
                }
                let q =
                    Rect::from_center_size(pos2(r.right() - 15.0, r.center().y), Vec2::splat(28.0));
                let a = look::tap(ui, "Take this step away", q);
                look::icon(ui.painter(), icon::CLOSE, q.center(), 12.0, 2.2, c.muted);
                if a.clicked() {
                    gone = Some(i);
                }
                if now.2.is_empty() {
                    return;
                }
                let choices: Vec<String> = match d {
                    Do::Open(_) | Do::Show(_) | Do::Hide(_) => menu::names(&doc.menus()),
                    Do::Scene(_) => doc.scenes(),
                    Do::Reset(_) => vec!["settings".into(), "keys".into()],
                    _ => vec![],
                };
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
                let room = if choices.is_empty() { 0.0 } else { 40.0 };
                let mut t = d.about();
                if words_at(
                    ui,
                    c,
                    Rect::from_min_max(r.min + vec2(16.0, 0.0), pos2(r.right() - room, r.bottom())),
                    now.2,
                    &mut t,
                ) && let Ok(n) = Do::parse(&format!("{} {t}", now.0))
                {
                    *d = n;
                }
                if !choices.is_empty() {
                    let all: Vec<(String, String)> =
                        choices.into_iter().map(|n| (n, String::new())).collect();
                    if let Some(k) = w::list_at(
                        ui,
                        c,
                        Rect::from_min_max(pos2(r.right() - 36.0, r.top()), r.max),
                        "name",
                        "",
                        &all,
                    ) && let Ok(n) = Do::parse(&format!("{} {}", now.0, all[k].0))
                    {
                        *d = n;
                    }
                }
            });
        }
        if let Some(i) = gone {
            e.does.remove(i);
        }
        if w::wide(
            ui,
            c,
            if e.does.is_empty() {
                "Choose what it does"
            } else {
                "And then"
            },
            Some(icon::PLUS),
            look::Kind::Plain,
        ) {
            e.does.push(if e.does.is_empty() {
                Do::Close
            } else {
                Do::Send("pressed".into())
            });
        }
        if e.does.is_empty() {
            w::about(ui, c, "Scripts hear every press too, with on(\"press\").");
        }
        words(
            ui,
            c,
            "Sound",
            "A sound of the project, or none. Empty for the usual one",
            &mut e.sound,
        );
        w::switch(
            ui,
            c,
            "Chosen first",
            "Where the gamepad starts when the screen opens",
            &mut e.first,
        );
    });
}

/// An action that is right as it is, to begin with.
fn first_of(word: &str, doc: &Doc) -> Do {
    let scene = doc.file.clone();
    let rest = match word {
        "open" => "settings",
        "show" | "hide" => "hud-action",
        "scene" => &scene,
        "send" => "pressed",
        "set" => "value 1",
        "add" => "coins 1",
        "flip" => "on",
        "save" | "load" => "slot-1",
        "bind" => "jump",
        "reset" => "settings",
        _ => "",
    };
    Do::parse(&format!("{word} {rest}")).unwrap_or(Do::Close)
}

/// Where it is and how it holds on.
fn place(ui: &mut Ui, c: &Palette, e: &mut Element, s: &Screen) {
    let flows = s.get(&e.parent).is_some_and(|p| p.flow != Flow::Free);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    let pad = Rect::from_min_size(r.min, Vec2::splat(92.0));
    ui.painter().rect_filled(pad, look::round(14.0), c.fill);
    for (i, (a, name)) in Anchor::ALL.iter().enumerate() {
        let at = pad.min + vec2(18.0 + (i % 3) as f32 * 28.0, 18.0 + (i / 3) as f32 * 28.0);
        let b = look::tap(
            ui,
            &format!("Hold on to: {name}"),
            Rect::from_center_size(at, Vec2::splat(26.0)),
        );
        let (p, on) = (ui.painter(), e.at == *a);
        p.circle_filled(
            at,
            if on {
                7.0
            } else {
                3.5 + 2.0 * look::lit(ui, &b)
            },
            if on { look::ORANGE } else { c.muted },
        );
        if b.on_hover_text(format!(
            "{name}: it keeps its distance from there in every window"
        ))
        .clicked()
            && !on
        {
            e.at = *a;
            // Where it was before means something else from here.
            (e.x, e.y) = (e.x.abs().min(400.0), e.y.abs().min(400.0));
            let (sx, sy) = a.sides();
            if sx == 0 {
                e.x = 0.0;
            }
            if sy == 0 {
                e.y = 0.0;
            }
        }
    }
    let x = pad.right() + 10.0;
    let half = (r.right() - x - 6.0) * 0.5;
    let at = |i: usize, k: usize| {
        Rect::from_min_size(
            pos2(x + i as f32 * (half + 6.0), r.top() + k as f32 * 40.0 + 6.0),
            vec2(half, 34.0),
        )
    };
    let letter = |l: &'static str| Some((l, c.muted));
    w::number(
        ui,
        c,
        at(0, 0),
        "Right",
        &mut e.x,
        1.0,
        (-4000.0, 4000.0),
        "",
        letter("X"),
    );
    w::number(
        ui,
        c,
        at(1, 0),
        "Down",
        &mut e.y,
        1.0,
        (-4000.0, 4000.0),
        "",
        letter("Y"),
    );
    w::number(
        ui,
        c,
        at(0, 1),
        "Width, 0 for what fits",
        &mut e.w,
        1.0,
        (0.0, 4000.0),
        "",
        letter("W"),
    );
    w::number(
        ui,
        c,
        at(1, 1),
        "Height, 0 for what fits",
        &mut e.h,
        1.0,
        (0.0, 4000.0),
        "",
        letter("H"),
    );
    if flows {
        w::about(
            ui,
            c,
            "It lies in a row, column or grid, which decides where it is. Pull it to change its turn.",
        );
    }
    w::choice(
        ui,
        c,
        "As long as what it lies in",
        &mut e.stretch,
        Stretch::ALL,
    );
    let mut all = vec![("The screen".to_string(), String::new())];
    let ids: Vec<&str> = s
        .elements
        .iter()
        .filter(|o| {
            matches!(o.kind, Kind::Box | Kind::Button) && o.id != e.id && !s.lies_in(&o.id, &e.id)
        })
        .map(|o| o.id.as_str())
        .collect();
    all.extend(ids.iter().map(|i| (i.to_string(), String::new())));
    let now = if e.parent.is_empty() {
        "The screen"
    } else {
        &e.parent
    };
    if let Some(i) = w::list(ui, c, "Lies in", "", now, &all) {
        e.parent = if i == 0 {
            String::new()
        } else {
            ids[i - 1].into()
        };
    }
}

/// How what lies in a panel is put in order.
fn inside(ui: &mut Ui, c: &Palette, e: &mut Element, s: &Screen) {
    w::choice(ui, c, "", &mut e.flow, Flow::ALL);
    if e.flow != Flow::Free {
        maybe_number(ui, c, "Space between", &mut e.gap, 0.0, (0.0, 100.0));
        let mut align = e.align.unwrap_or(Align::Left);
        if w::choice(ui, c, "", &mut align, Align::ALL) {
            e.align = Some(align);
        }
    }
    maybe_number(ui, c, "Space around", &mut e.pad, 0.0, (0.0, 120.0));
    if e.flow == Flow::Grid {
        let mut n = e.columns as f32;
        if w::slider(ui, c, "Columns", "", &mut n, (1.0, 16.0), "", None) {
            e.columns = n.round() as u32;
        }
    }
    w::switch(
        ui,
        c,
        "Can be scrolled",
        "When more is in it than fits",
        &mut e.scroll,
    );
    let mut all = vec![("Nothing".to_string(), String::new())];
    let known = s.example_values();
    all.extend(
        known
            .iter()
            .filter(|(_, v)| v.is_array())
            .map(|(k, _)| (k.clone(), String::new())),
    );
    all.extend(
        ["saved_games", "actions"]
            .into_iter()
            .filter(|n| !known.contains_key(*n))
            .map(|n| (n.to_string(), "Comes from the engine".to_string())),
    );
    let now = if e.each.is_empty() {
        "Nothing"
    } else {
        &e.each
    };
    if let Some(i) = w::list(
        ui,
        c,
        "Repeat for",
        "What lies in it is there once for every entry of this list",
        now,
        &all,
    ) {
        e.each = if i == 0 {
            String::new()
        } else {
            all[i].0.clone()
        };
    }
    if !e.each.is_empty() {
        let mut n = e.least as f32;
        if w::slider(
            ui,
            c,
            "Places",
            "Empty ones fill up to this many",
            &mut n,
            (0.0, 80.0),
            "",
            Some(0.0),
        ) {
            e.least = n.round() as u32;
        }
    }
}

// Lines that only this page has.

fn side(ui: &Ui, c: &Palette, r: Rect, name: &str, hint: &str) {
    look::short(
        ui.painter(),
        pos2(r.left() + 4.0, r.center().y),
        name,
        14.0,
        450.0,
        c.ink,
        92.0,
    );
    if !hint.is_empty() {
        let q = Rect::from_min_size(r.min, vec2(80.0, r.height()));
        ui.interact(q, ui.scope_id().with(("about", name)), Sense::hover())
            .on_hover_ui(|ui| w::tip(ui, c, hint));
    }
}

/// A setting that the theme decides until somebody changes it. A double click gives it back.
fn maybe_number(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    v: &mut Option<f32>,
    usual: f32,
    range: (f32, f32),
) {
    let mut now = v.unwrap_or(usual);
    if w::slider(
        ui,
        c,
        name,
        "Click twice for what the theme says",
        &mut now,
        range,
        "",
        Some(usual),
    ) {
        *v = (now != usual).then(|| {
            if range.1 > 20.0 {
                now.round()
            } else {
                (now * 10.0).round() / 10.0
            }
        });
    }
}

/// A line of text that is only given on when it makes sense, and never changes under the fingers.
fn words_at(ui: &mut Ui, c: &Palette, r: Rect, hint: &str, v: &mut String) -> bool {
    let id = ui.scope_id().with(("typed", hint, r.min.x as i32));
    let mut t: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| v.clone());
    let a = w::field(ui, c, r, &mut t, hint, None);
    if a.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    let changed = a.changed() && t != *v;
    if changed {
        *v = t;
    }
    changed
}
fn words(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut String) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    side(ui, c, r, name, hint);
    ui.push_id(name, |ui| {
        words_at(
            ui,
            c,
            Rect::from_min_max(pos2(r.left() + 96.0, r.top()), r.max),
            "",
            v,
        )
    })
    .inner
}

/// Several lines of text.
fn many_words(ui: &mut Ui, c: &Palette, name: &str, v: &mut String, write: bool) {
    w::label(ui, c, name);
    let rows = v.matches('\n').count().clamp(1, 7) + 1;
    let (r, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * 18.0 + 16.0),
        Sense::hover(),
    );
    ui.painter().rect_filled(r, look::round(12.0), c.fill);
    let ink = c.ink;
    let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, wide: f32| {
        ui.painter()
            .layout_job(look::job(t.as_str(), 14.0, 500.0, ink, wide))
    };
    let q = r.shrink2(vec2(12.0, 8.0));
    let edit = egui::TextEdit::multiline(v)
        .id(ui.scope_id().with("words"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(q.width())
        .desired_rows(rows)
        .layouter(&mut lay);
    // The room for it is taken already.
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(q));
    inside.set_clip_rect(q.expand(2.0).intersect(ui.clip_rect()));
    let a = inside.add(edit);
    if write {
        a.request_focus();
    }
    if a.has_focus() {
        ui.painter().rect_stroke(
            r,
            look::round(12.0),
            Stroke::new(2.0, look::ORANGE),
            StrokeKind::Inside,
        );
    }
    a.on_hover_text(
        "{health} shows a value, {key:jump} the key of an action, {time:time} a time as 1:15",
    );
}

/// A colour of the theme or an own one, and how solid it is.
fn paint_line(
    ui: &mut Ui,
    c: &Palette,
    skin: &Skin,
    name: &str,
    hint: &str,
    v: &mut Option<Paint>,
    _: Option<Paint>,
) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    side(ui, c, r, name, hint);
    let q = Rect::from_min_max(pos2(r.left() + 120.0, r.top()), r.max);
    let a = look::tap(ui, &format!("Colour {name}"), q);
    let p = ui.painter();
    p.rect_filled(
        q,
        look::round(12.0),
        look::hover(c, c.fill, look::lit(ui, &a)),
    );
    let dot = Rect::from_min_size(q.min + vec2(6.0, 6.0), vec2(24.0, 24.0));
    let words = match v {
        Some(v) => {
            p.rect_filled(dot, look::round(8.0), w::paint(skin.rgb(*v)));
            let n = v
                .color
                .map_or_else(|own| own.to_string(), |r| role_name(r).to_string());
            if v.solid < 100 {
                format!("{n} {}%", v.solid)
            } else {
                n
            }
        }
        None => {
            p.line_segment(
                [
                    dot.left_bottom() + vec2(4.0, -4.0),
                    dot.right_top() + vec2(-4.0, 4.0),
                ],
                Stroke::new(1.6, c.muted),
            );
            "As the theme".into()
        }
    };
    p.rect_stroke(
        dot,
        look::round(8.0),
        Stroke::new(1.0, c.ink.gamma_multiply(0.18)),
        StrokeKind::Inside,
    );
    look::short(
        p,
        pos2(dot.right() + 9.0, q.center().y),
        &words,
        13.5,
        500.0,
        c.ink,
        q.right() - dot.right() - 16.0,
    );
    look::focus(p, &a, q.shrink(3.0), 9.0);
    w::menu(c, &a, 244.0, |ui| {
        if w::entry(ui, c, "As the theme", "", v.is_none()) {
            *v = None;
        }
        let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
        for (i, (role, _)) in Role::ALL.into_iter().enumerate() {
            let q = Rect::from_min_size(
                whole.min + vec2((i % 5) as f32 * 49.0, (i / 5) as f32 * 48.0 + 2.0),
                vec2(44.0, 42.0),
            );
            let on = v.is_some_and(|v| v.color == Ok(role));
            let b = look::tap(ui, role_name(role), q);
            let p = ui.painter();
            p.rect_filled(q, look::round(11.0), w::paint(skin.role(role)));
            p.rect_stroke(
                q,
                look::round(11.0),
                if on {
                    Stroke::new(3.0, look::ORANGE)
                } else {
                    Stroke::new(1.0, c.ink.gamma_multiply(0.2))
                },
                StrokeKind::Inside,
            );
            if b.on_hover_text(role_name(role)).clicked() {
                *v = Some(Paint {
                    color: Ok(role),
                    solid: v.map_or(100, |v| v.solid),
                });
            }
        }
        let mut own = v.map_or(skin.role(Role::Accent), |v| skin.rgb(v));
        if w::color(
            ui,
            c,
            "Own colour",
            "Themes don't change this one",
            &mut own,
        ) {
            *v = Some(Paint {
                color: Err(own),
                solid: v.map_or(100, |v| v.solid),
            });
        }
        if let Some(v) = v {
            let mut n = v.solid as f32;
            if w::slider(
                ui,
                c,
                "Solid",
                "Below 100 what is behind shows through",
                &mut n,
                (0.0, 100.0),
                "%",
                Some(100.0),
            ) {
                v.solid = n.round() as u8;
            }
        }
    });
}

/// An icon of the engine or a picture of the project.
fn picture(ui: &mut Ui, c: &Palette, name: &str, v: &mut String, doc: &Doc, icons: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    side(
        ui,
        c,
        r,
        name,
        "Put .png, .jpg, .webp or .svg files into the project's pictures folder for your own",
    );
    let q = Rect::from_min_max(pos2(r.left() + 120.0, r.top()), r.max);
    let a = look::tap(ui, &format!("Choose {name}"), q);
    let p = ui.painter();
    p.rect_filled(
        q,
        look::round(12.0),
        look::hover(c, c.fill, look::lit(ui, &a)),
    );
    let now = v.strip_prefix("icon:").and_then(paint::icon);
    if let Some(i) = now {
        look::icon(
            p,
            i.2,
            pos2(q.left() + 18.0, q.center().y),
            17.0,
            1.8,
            c.ink,
        );
    }
    let words = if v.is_empty() {
        "None".to_string()
    } else {
        w::spoken(v.trim_start_matches("icon:"))
    };
    look::short(
        p,
        pos2(
            q.left() + if now.is_some() { 34.0 } else { 12.0 },
            q.center().y,
        ),
        &words,
        13.5,
        500.0,
        c.ink,
        q.width() - 44.0,
    );
    look::icon(
        p,
        icon::DOWN,
        pos2(q.right() - 17.0, q.center().y),
        13.0,
        2.4,
        c.muted,
    );
    look::focus(p, &a, q.shrink(3.0), 9.0);
    w::menu(c, &a, 272.0, |ui| {
        egui::ScrollArea::vertical().max_height(360.0).min_scrolled_height(360.0).show(ui, |ui| {
            if w::entry(ui, c, "None", "", v.is_empty()) {
                v.clear();
            }
            let files = doc.names("pictures", paint::PICTURE_FILES);
            for n in &files {
                if w::row(ui, c, &w::spoken(n), Some(icon::SCENE), "", "", v == n) {
                    *v = n.clone();
                }
            }
            if files.is_empty() && !icons {
                w::about(ui, c, "Put pictures into the folder pictures of this project, and they are here to choose.");
            }
            if !icons {
                return;
            }
            let rows = paint::ICONS_ALL.len().div_ceil(7);
            let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * 37.0), Sense::hover());
            for (i, (n, _, path)) in paint::ICONS_ALL.iter().enumerate() {
                let q = Rect::from_min_size(whole.min + vec2((i % 7) as f32 * 37.0, (i / 7) as f32 * 37.0), Vec2::splat(34.0));
                if !ui.is_rect_visible(q) {
                    continue;
                }
                let on = v.strip_prefix("icon:") == Some(n);
                let b = look::tap(ui, n, q);
                ui.painter().rect_filled(q, look::round(10.0), if on { c.main } else { c.fill.gamma_multiply(0.5 + 0.5 * look::lit(ui, &b)) });
                look::icon(ui.painter(), path, q.center(), 19.0, 1.7, if on { c.on_main } else { c.ink });
                if b.on_hover_text(w::spoken(n)).clicked() {
                    *v = format!("icon:{n}");
                }
            }
        });
    });
}

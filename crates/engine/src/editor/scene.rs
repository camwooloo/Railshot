//! The page for the scene: a large view with the handles, the list of objects, their settings, and a shelf of things to put in.

use super::view::{self, Handle, Lens, Tool};
use super::widgets::{self as w, Kind, Palette, icon, look, plain, spoken};
use super::{Action, Editor, Facts, Next, history, save};
use crate::character;
use crate::doc::Doc;
use crate::foes;
use crate::reflex::Reflex;
use crate::render::{Quality, Upscale};
use crate::scene::{Light, LightKind, Material, Object, PlayerKind, Rgb, Shape};
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use glam::{Quat, Vec3};
use railshot_front::home::{Desk, Want};

const SNAP: f32 = 0.25;
const SNAP_TURN: f32 = 15.0;

#[derive(Clone, Copy, PartialEq)]
enum Shelf {
    Shapes,
    Lights,
    Blocks,
    Models,
    Characters,
    Enemies,
    Weapons,
}

/// What a card on the shelf puts into the scene.
#[derive(Clone, PartialEq)]
enum Thing {
    Shape(Shape),
    Light(LightKind),
    Model(String),
    Enemy(usize),
    Weapon(&'static crate::arms::Arm),
}

struct Drag {
    handle: Handle,
    turn: Quat,
    /// The objects as they were, the one with the handles first.
    start: Vec<Object>,
    grab: Vec3,
    from: Pos2,
}

pub struct Page {
    tool: Tool,
    /// The handles turn with the object.
    own: bool,
    snap: bool,
    /// Selected together with the one that the document knows about.
    pub more: Vec<u32>,
    drag: Option<Drag>,
    search: String,
    shelf: Shelf,
    shelf_open: bool,
    theme: Option<&'static str>,
    shelf_find: String,
    pub bare: bool,
    save_name: Option<String>,
    /// A card that is being pulled into the view.
    carry: Option<(Thing, String)>,
    shown: Option<u32>,
    /// The enemy whose patrol gets another place with every press on the ground.
    pub route: Option<u32>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            tool: Tool::Move,
            own: false,
            snap: false,
            more: vec![],
            drag: None,
            search: String::new(),
            shelf: Shelf::Blocks,
            shelf_open: true,
            theme: None,
            shelf_find: String::new(),
            bare: false,
            save_name: None,
            carry: None,
            shown: None,
            route: None,
        }
    }
}

impl Editor {
    pub(super) fn scene_keys(&mut self, ui: &Ui, doc: &mut Doc) {
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND, Key::D) {
            self.duplicate(doc);
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.delete(doc);
        }
        if hit(Modifiers::NONE, Key::Escape) && self.scene.route.take().is_none() {
            doc.selected = None;
            self.scene.more.clear();
        }
        for (key, tool) in [
            (Key::Q, Tool::Pick),
            (Key::W, Tool::Move),
            (Key::E, Tool::Turn),
            (Key::R, Tool::Size),
        ] {
            if hit(Modifiers::NONE, key) {
                self.scene.tool = tool;
            }
        }
        if hit(Modifiers::NONE, Key::G) {
            self.scene.snap = !self.scene.snap;
        }
        if hit(Modifiers::NONE, Key::H) {
            self.scene.bare = !self.scene.bare;
        }
        if hit(Modifiers::NONE, Key::F) {
            self.go_near(doc);
        }
    }

    fn go_near(&mut self, doc: &Doc) {
        if let Some(o) = doc.selected.and_then(|id| doc.scene.get(id)) {
            let (at, rot) = (self.before(o), self.view().rot);
            self.glide_to(at, rot);
        }
    }

    fn chosen(&self, doc: &Doc) -> Vec<u32> {
        doc.selected
            .into_iter()
            .chain(
                self.scene
                    .more
                    .iter()
                    .copied()
                    .filter(|m| Some(*m) != doc.selected && doc.scene.get(*m).is_some()),
            )
            .collect()
    }

    fn duplicate(&mut self, doc: &mut Doc) {
        let all: Vec<Object> = self
            .chosen(doc)
            .into_iter()
            .filter_map(|id| doc.scene.get(id).cloned())
            .collect();
        let Some(by) = all.first().map(|o| o.size[0].max(0.25)) else {
            return;
        };
        let made = doc.edit(|s, _| {
            Ok(all
                .into_iter()
                .map(|mut o| {
                    o.position[0] += by;
                    if !o.name.ends_with(" copy") {
                        o.name += " copy";
                    }
                    s.add(o)
                })
                .collect::<Vec<u32>>())
        });
        if let Ok(ids) = made {
            doc.selected = ids.first().copied();
            self.scene.more = ids.into_iter().skip(1).collect();
        }
    }

    fn delete(&mut self, doc: &mut Doc) {
        let gone = self.chosen(doc);
        if !gone.is_empty() {
            let _ = doc.edit(|s, _| {
                s.objects.retain(|o| !gone.contains(&o.id));
                Ok(())
            });
            doc.selected = None;
            self.scene.more.clear();
        }
    }

    /// Select one, or add it to the others.
    fn select(&mut self, doc: &mut Doc, id: Option<u32>, together: bool) {
        let more = &mut self.scene.more;
        match (id, together) {
            (Some(id), true) if doc.selected == Some(id) => doc.selected = more.pop(),
            (Some(id), true) if more.contains(&id) => more.retain(|m| *m != id),
            (Some(id), true) => more.extend(doc.selected.replace(id)),
            (None, true) => {}
            _ => {
                doc.selected = id;
                more.clear();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn scene_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        facts: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        let show =
            ui.ctx()
                .animate_bool_with_time(ui.scope_id().with("panels"), !self.scene.bare, 0.22);
        let away = (1.0 - show) * 360.0;
        let left = Rect::from_min_max(
            body.min + vec2(14.0 - away, 14.0),
            pos2(body.left() + 252.0 - away, body.bottom() - 14.0),
        );
        let right = Rect::from_min_max(
            pos2(body.right() - 322.0 + away, body.top() + 14.0),
            body.max - vec2(14.0 - away, 14.0),
        );
        let (x0, x1) = (
            left.right().max(body.left()) + 14.0,
            right.left().min(body.right()) - 14.0,
        );
        let tall = egui::lerp(
            50.0..=if self.scene.shelf == Shelf::Blocks {
                208.0
            } else {
                172.0
            },
            ui.ctx().animate_bool_with_time(
                ui.scope_id().with("shelf"),
                self.scene.shelf_open,
                0.18,
            ),
        );
        let shelf = Rect::from_min_max(
            pos2(x0, body.bottom() - 14.0 - tall + away),
            pos2(x1, body.bottom() - 14.0 + away),
        );
        let middle = Rect::from_min_max(pos2(x0, body.top() + 14.0), pos2(x1, shelf.top() - 14.0));

        self.room(ui, body, doc);
        self.tools(ui, pos2(middle.center().x, middle.top() + 24.0));
        speed(ui, &c, middle.min, facts, actions);
        if let Some(way) = view::compass(
            ui,
            &c,
            pos2(middle.right() - 42.0, middle.top() + 42.0),
            &self.view(),
        ) {
            // Around what is selected, or what is in front.
            let at = doc
                .selected
                .and_then(|id| doc.scene.get(id))
                .map_or(self.eye + self.view().rot * Vec3::NEG_Z * 8.0, |o| o.pos());
            let far = self.eye.distance(at).max(2.0);
            let rot = if way.y.abs() > 0.5 {
                Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-way.y * 1.55)
            } else {
                Quat::from_rotation_y(way.x.atan2(way.z))
            };
            self.glide_to(at + rot * Vec3::Z * far, rot);
        }
        if show > 0.01 {
            self.list(ui, left, doc);
            self.settings(ui, right, doc, actions);
            self.shelf(ui, shelf, doc, actions);
        }
        self.head(ui, head, doc, actions);
        self.drop_thing(ui, middle, doc, actions);
        if self.flying {
            let g = look::galley(
                ui.painter(),
                &format!(
                    "WASD to fly, Q and E for down and up, Shift for faster, wheel for speed: {} m/s",
                    plain(self.speed, 1)
                ),
                14.0,
                500.0,
                Color32::WHITE,
                f32::INFINITY,
            );
            let r = Rect::from_center_size(
                pos2(middle.center().x, middle.bottom() - 24.0),
                g.size() + vec2(36.0, 18.0),
            );
            ui.painter()
                .rect_filled(r, look::round(20.0), Color32::from_black_alpha(190));
            ui.painter()
                .galley(r.center() - g.size() * 0.5, g, Color32::WHITE);
        }
    }

    /// The scene's menu, undo and save. Every page that changes the open scene has it.
    pub(super) fn head(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        let float = Palette { fill: c.panel, ..c };
        let y = r.center().y;
        if let Some(name) = &mut self.scene.save_name {
            let q = Rect::from_min_size(pos2(r.left(), y - 21.0), vec2(250.0, 42.0));
            ui.painter().rect_filled(q, look::round(21.0), c.panel);
            let a = w::field(
                ui,
                &float,
                q.shrink2(vec2(8.0, 2.0)),
                name,
                "Name of the new scene",
                None,
            );
            let (ok, p) = look::pill(
                ui,
                &c,
                pos2(q.right() + 8.0, y - 21.0),
                false,
                42.0,
                Kind::Hot,
                Some(icon::SAVE),
                "Save",
            );
            let (no, _) = look::pill(
                ui,
                &float,
                pos2(p.right() + 8.0, y - 21.0),
                false,
                42.0,
                Kind::Plain,
                None,
                "Cancel",
            );
            if ok.clicked() || a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let name = name.trim().to_string();
                match doc.save(Some(&name)) {
                    Ok(f) => {
                        self.scene.save_name = None;
                        actions.push(Action::Note(format!("Saved {f}")));
                    }
                    Err(e) => actions.push(Action::Note(format!("It could not be saved: {e}"))),
                }
            } else if no.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.scene.save_name = None;
            }
            return;
        }
        let g = look::galley(ui.painter(), &doc.scene.name, 16.0, 600.0, c.ink, 260.0);
        let q = Rect::from_min_size(
            pos2(r.left(), y - 23.0),
            vec2(g.size().x.max(90.0) + 84.0, 46.0),
        );
        let a = look::tap(ui, "Scene menu", q);
        let p = ui.painter();
        p.rect_filled(
            q,
            look::round(23.0),
            look::hover(&c, c.panel, look::lit(ui, &a)),
        );
        look::tile(
            p,
            &c,
            Rect::from_center_size(pos2(q.left() + 24.0, y), Vec2::splat(32.0)),
            icon::SCENE,
            look::HOT,
        );
        p.galley(pos2(q.left() + 48.0, y - g.size().y * 0.5), g, c.ink);
        look::icon(p, icon::DOWN, pos2(q.right() - 22.0, y), 13.0, 2.4, c.muted);
        look::focus(p, &a, q, 23.0);
        w::menu(&c, &a, 290.0, |ui| self.scene_menu(ui, doc, actions));

        history(ui, &c, pos2(r.right(), y), doc, actions);
    }

    fn scene_menu(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        if w::row(ui, &c, "Save", Some(icon::SAVE), "Ctrl S", "", false) {
            actions.push(save(doc));
        }
        if w::row(
            ui,
            &c,
            "Save under a new name",
            Some(icon::COPY),
            "",
            "",
            false,
        ) {
            self.scene.save_name = Some(format!("{}-2", doc.file));
        }
        if w::row(ui, &c, "New, empty scene", Some(icon::PLUS), "", "", false) {
            self.replace(
                doc,
                Want::Game {
                    id: "blank",
                    play: false,
                },
                actions,
            );
        }
        if w::row(
            ui,
            &c,
            "Import a model",
            Some(icon::IMPORT),
            "",
            "GLB, glTF, FBX, OBJ, STL or a 3D Builds export. You can also drop files on the window",
            false,
        ) {
            actions.push(Action::Choose { folder: false });
        }
        if w::row(
            ui,
            &c,
            "Import a folder",
            Some(icon::FOLDER),
            "",
            "An unpacked download with a model and its pictures, or only the pictures of a material",
            false,
        ) {
            actions.push(Action::Choose { folder: true });
        }
        w::gap_line(ui, &c);
        w::label(ui, &c, "Open");
        let find = w::search(ui, &c, "scene find");
        ScrollArea::vertical()
            .max_height(300.0)
            .min_scrolled_height(300.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for name in doc
                    .scenes()
                    .into_iter()
                    .filter(|n| find.is_empty() || n.replace('-', " ").contains(&find))
                {
                    if w::entry(ui, &c, &spoken(&name), "", name == doc.file) {
                        self.replace(doc, Want::Scene { name, play: false }, actions);
                    }
                }
            });
    }

    fn replace(&mut self, doc: &mut Doc, want: Want, actions: &mut Vec<Action>) {
        if !self.ask_first(doc, Next::Want(want.clone())) {
            actions.push(Action::Do(Next::Want(want)));
        }
    }

    /// The tools in the middle at the top.
    fn tools(&mut self, ui: &mut Ui, at: Pos2) {
        let c = self.colours;
        let r = Rect::from_center_size(at, vec2(352.0, 48.0));
        let p = w::float(ui, &c, r, 24.0);
        let mut x = r.left() + 27.0;
        let s = &mut self.scene;
        for (tool, name, key, path) in [
            (Tool::Pick, "Select", "Q", icon::POINTER),
            (Tool::Move, "Move", "W", icon::MOVE),
            (Tool::Turn, "Turn", "E", icon::TURN),
            (Tool::Size, "Size", "R", icon::SIZE),
        ] {
            if w::tool(ui, &c, pos2(x, at.y), name, key, path, s.tool == tool) {
                s.tool = tool;
            }
            x += 42.0;
        }
        p.vline(x - 10.0, r.y_range().shrink(14.0), Stroke::new(1.5, c.dots));
        x += 12.0;
        if w::tool(
            ui,
            &c,
            pos2(x, at.y),
            "Steps of 25 cm and 15 degrees. Holding Ctrl does the same",
            "G",
            icon::MAGNET,
            s.snap,
        ) {
            s.snap = !s.snap;
        }
        x += 42.0;
        let (words, path) = if s.own {
            ("The handles turn with the object", icon::CUBE)
        } else {
            ("The handles follow the world", icon::GLOBE)
        };
        if w::tool(ui, &c, pos2(x, at.y), words, "", path, false) {
            s.own = !s.own;
        }
        x += 42.0;
        if w::tool(
            ui,
            &c,
            pos2(x, at.y),
            if s.bare {
                "Show the panels"
            } else {
                "Only the scene"
            },
            "H",
            icon::FRAME,
            s.bare,
        ) {
            s.bare = !s.bare;
        }
    }

    fn list(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        look::text(
            &p,
            r.min + vec2(18.0, 27.0),
            Align2::LEFT_CENTER,
            "Objects",
            17.0,
            600.0,
            c.ink,
        );
        look::text(
            &p,
            pos2(r.right() - 18.0, r.top() + 27.0),
            Align2::RIGHT_CENTER,
            &doc.scene.objects.len().to_string(),
            13.0,
            450.0,
            c.muted,
        );
        w::field(
            ui,
            &c,
            Rect::from_min_size(r.min + vec2(10.0, 48.0), vec2(r.width() - 20.0, 36.0)),
            &mut self.scene.search,
            "Find",
            Some(icon::SEARCH),
        );
        let find = self.scene.search.to_lowercase();
        let rows: Vec<(u32, usize)> = doc
            .scene
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| find.is_empty() || o.name.to_lowercase().contains(&find))
            .map(|(i, o)| (o.id, i))
            .collect();
        let place = Rect::from_min_max(r.min + vec2(8.0, 92.0), r.max - vec2(8.0, 12.0));
        let (mut flip, mut pressed, mut near) = (None, None, None);
        // Something that was picked in the view comes into the list.
        let jump = if self.scene.shown != doc.selected {
            doc.selected
                .and_then(|id| rows.iter().position(|x| x.0 == id))
        } else {
            None
        };
        self.scene.shown = doc.selected;
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut area = ScrollArea::vertical().id_salt("objects").auto_shrink(false);
            if let Some(n) = jump {
                area =
                    area.vertical_scroll_offset((n as f32 * 32.0 - place.height() * 0.4).max(0.0));
            }
            area.show_rows(ui, 30.0, rows.len(), |ui, range| {
                for (id, i) in &rows[range] {
                    let o = &doc.scene.objects[*i];
                    let (q, _) =
                        ui.allocate_exact_size(vec2(place.width() - 4.0, 30.0), Sense::hover());
                    let a = ui.interact(q, ui.scope_id().with(("object", id)), Sense::click());
                    let over = ui.rect_contains_pointer(q);
                    let (main, on) = (
                        doc.selected == Some(*id),
                        doc.selected == Some(*id) || self.scene.more.contains(id),
                    );
                    let p = ui.painter();
                    let back = if main {
                        c.main
                    } else if on {
                        look::ORANGE.gamma_multiply(0.22)
                    } else if over {
                        c.fill
                    } else {
                        Color32::TRANSPARENT
                    };
                    p.rect_filled(q, look::round(10.0), back);
                    let ink = if main {
                        c.on_main
                    } else if o.visible {
                        c.ink
                    } else {
                        c.muted
                    };
                    look::icon(
                        p,
                        shape_icon(o),
                        pos2(q.left() + 17.0, q.center().y),
                        16.0,
                        1.8,
                        if main { c.main_icon } else { c.muted },
                    );
                    let tools = over || !o.visible || o.locked;
                    look::short(
                        p,
                        pos2(q.left() + 32.0, q.center().y),
                        &o.name,
                        13.5,
                        if on { 600.0 } else { 450.0 },
                        ink,
                        q.width() - if tools { 82.0 } else { 40.0 },
                    );
                    let mut small = |x: f32, name: &str, path: &str, on: bool, what: u8| {
                        if !(over || on) {
                            return;
                        }
                        let at = pos2(q.right() - x, q.center().y);
                        let b = look::tap(
                            ui,
                            &format!("{name} {id}"),
                            Rect::from_center_size(at, Vec2::splat(22.0)),
                        );
                        look::icon(
                            ui.painter(),
                            path,
                            at,
                            15.0,
                            1.9,
                            if main {
                                c.on_main
                            } else {
                                look::mix(c.muted, c.ink, look::lit(ui, &b))
                            },
                        );
                        if b.on_hover_text(name).clicked() {
                            flip = Some((*id, what));
                        }
                    };
                    small(
                        36.0,
                        if o.visible { "Hide" } else { "Show" },
                        if o.visible { icon::EYE } else { icon::HIDDEN },
                        !o.visible,
                        0,
                    );
                    small(
                        14.0,
                        if o.locked {
                            "Unlock"
                        } else {
                            "Lock, so that clicks in the view go past it"
                        },
                        icon::LOCK,
                        o.locked,
                        1,
                    );
                    if a.double_clicked() {
                        near = Some(*id);
                    }
                    if a.clicked() {
                        pressed = Some(*id);
                    }
                }
            });
        });
        if let Some((id, what)) = flip {
            if let Some(mut o) = doc.scene.get(id).cloned() {
                if what == 0 {
                    o.visible = !o.visible
                } else {
                    o.locked = !o.locked
                }
                doc.edit_live(o);
            }
        } else if let Some(id) = pressed {
            let together = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            self.select(doc, Some(id), together);
            self.scene.shown = doc.selected;
        }
        if let Some(id) = near {
            doc.selected = Some(id);
            self.go_near(doc);
        }
    }

    /// The view: picking, handles and flying.
    fn room(&mut self, ui: &mut Ui, rect: Rect, doc: &mut Doc) {
        let r = ui.interact(rect, ui.scope_id().with("room"), Sense::click_and_drag());
        let paint = ui.painter_at(rect.shrink(1.0));
        let (shift, ctrl, alt) =
            ui.input(|i| (i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
        if r.hovered() && ui.input(|i| i.pointer.secondary_pressed()) {
            (self.flying, self.glide) = (true, None);
        }
        if r.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta().y);
            if self.flying {
                self.speed = (self.speed * (scroll * 0.004).exp()).clamp(0.5, 60.0);
            } else if scroll != 0.0 {
                self.glide = None;
                // Faster when what lies under the mouse is far away.
                let ray = Lens {
                    view: self.view(),
                    rect,
                }
                .ray(r.hover_pos().unwrap_or(rect.center()));
                let far = (view::ground(doc, &ray) - ray.from)
                    .length()
                    .clamp(1.0, 60.0);
                self.eye += ray.dir * scroll * 0.0022 * far;
            }
        }
        if r.dragged_by(PointerButton::Middle) {
            self.glide = None;
            let d = r.drag_delta();
            let far = (view::ground(
                doc,
                &Lens {
                    view: self.view(),
                    rect,
                }
                .ray(rect.center()),
            ) - self.eye)
                .length()
                .clamp(2.0, 30.0);
            let k = far * (self.fov * 0.5).tan() * 2.0 / rect.height();
            self.eye += self.view().rot * Vec3::new(-d.x * k, d.y * k, 0.0);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let around = alt && self.scene.drag.is_none();
        if around && r.dragged_by(PointerButton::Primary) {
            self.glide = None;
            let at = doc
                .selected
                .and_then(|id| doc.scene.get(id))
                .map_or(self.eye + self.view().rot * Vec3::NEG_Z * 6.0, |o| o.pos());
            let (far, d) = (self.eye.distance(at), r.drag_delta());
            self.look(d.x * 0.006, d.y * 0.006);
            self.eye = at - self.view().rot * Vec3::NEG_Z * far;
        }
        let lens = Lens {
            view: self.view(),
            rect,
        };

        // Lights have no body, so they get a mark that can be clicked.
        let mut marks = vec![];
        for o in doc
            .scene
            .objects
            .iter()
            .filter(|o| o.light.is_some() && o.shape == Shape::None && o.visible)
        {
            if let Some(p) = lens
                .point(o.pos())
                .filter(|p| rect.shrink(8.0).contains(*p))
            {
                let on = doc.selected == Some(o.id) || self.scene.more.contains(&o.id);
                let tone = o
                    .light
                    .as_ref()
                    .map_or(Color32::WHITE, |l| w::paint(l.color));
                paint.circle(
                    p,
                    13.0,
                    Color32::from_black_alpha(150),
                    Stroke::new(
                        2.0,
                        if on {
                            look::ORANGE
                        } else {
                            Color32::from_white_alpha(120)
                        },
                    ),
                );
                look::icon(&paint, icon::LAMP, p, 15.0, 1.9, tone);
                marks.push((o.id, p));
            }
        }

        let busy = self.senses(ui, &paint, &lens, doc);
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| rect.contains(*p) || self.scene.drag.is_some());
        let mut hot = None;
        for o in self
            .chosen(doc)
            .into_iter()
            .skip(1)
            .filter_map(|id| doc.scene.get(id))
        {
            view::outline(&paint, &lens, o, false);
        }
        if let Some(o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() {
            view::outline(&paint, &lens, &o, true);
            let (tool, turn) = (
                self.scene.tool,
                view::frame(&o, self.scene.tool, self.scene.own),
            );
            // While something turns, its rings stay where they were.
            let turn = self.scene.drag.as_ref().map_or(turn, |d| d.turn);
            let all = view::handles(&lens, o.pos(), turn, tool);
            let held = self.scene.drag.as_ref().map(|d| d.handle);
            hot = held.or_else(|| {
                let p = pointer.filter(|_| r.hovered() && !self.flying && !around && !busy)?;
                // The whole size lies over the others in the middle.
                all.iter()
                    .find(|h| h.handle == Handle::All && h.is_near(p))
                    .or_else(|| all.iter().rev().find(|h| h.is_near(p)))
                    .map(|h| h.handle)
            });
            for h in &all {
                h.draw(
                    &paint,
                    hot == Some(h.handle),
                    held.is_some() && hot != Some(h.handle),
                );
            }
            if let Some(p) = pointer {
                if self.scene.drag.is_none()
                    && ui.input(|i| i.pointer.primary_pressed())
                    && let Some(handle) = hot
                    && let Some(grab) = view::slide(handle, o.pos(), turn, &lens.ray(p))
                {
                    let start = self
                        .chosen(doc)
                        .into_iter()
                        .filter_map(|id| doc.scene.get(id).cloned())
                        .collect();
                    self.scene.drag = Some(Drag {
                        handle,
                        turn,
                        start,
                        grab,
                        from: p,
                    });
                }
                if let Some(words) = self.pull(doc, &lens, p, self.scene.snap || ctrl, shift) {
                    let g =
                        look::galley(&paint, &words, 13.5, 600.0, Color32::WHITE, f32::INFINITY);
                    let q = Rect::from_min_size(p + vec2(18.0, 18.0), g.size() + vec2(20.0, 12.0));
                    paint.rect_filled(q, look::round(10.0), Color32::from_black_alpha(200));
                    paint.galley(q.min + vec2(10.0, 6.0), g, Color32::WHITE);
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.scene.drag = None;
        }
        if r.clicked_by(PointerButton::Primary)
            && hot.is_none()
            && !around
            && let Some(p) = pointer
        {
            if self.add_stop(doc, &lens, p) {
                return;
            }
            let mark = marks
                .iter()
                .find(|(_, at)| at.distance(p) < 14.0)
                .map(|m| m.0);
            let id = mark.or_else(|| view::pick(doc, &lens.ray(p)));
            self.select(doc, id, ctrl || shift);
        }
        if r.double_clicked() {
            self.go_near(doc);
        }
        if hot.is_some() {
            ui.ctx().set_cursor_icon(if self.scene.drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }
    }

    /// Follow the mouse with what is held. Gives back the numbers to show beside it.
    fn pull(
        &mut self,
        doc: &mut Doc,
        lens: &Lens,
        p: Pos2,
        snap: bool,
        fine: bool,
    ) -> Option<String> {
        let d = self.scene.drag.as_ref()?;
        let at = d.start.first()?.pos();
        let now = view::slide(d.handle, at, d.turn, &lens.ray(p))?;
        let slow = if fine { 0.2 } else { 1.0 };
        match d.handle {
            Handle::Axis(_) | Handle::Plane(_) => {
                let back = d.turn.inverse();
                let mut by = back * (now - d.grab) * slow;
                if snap {
                    // Along the world, things land on even places. Along an object, only the way is even.
                    let from = if d.turn == Quat::IDENTITY {
                        at
                    } else {
                        Vec3::ZERO
                    };
                    for i in 0..3 {
                        if by[i].abs() > 1e-5 {
                            by[i] = ((from[i] + by[i]) / SNAP).round() * SNAP - from[i];
                        }
                    }
                }
                let by = d.turn * by;
                for o in &d.start {
                    let to = ((o.pos() + by) * 1000.0).round() / 1000.0;
                    doc.edit_live(Object {
                        position: to.to_array(),
                        ..o.clone()
                    });
                }
                let to = at + by;
                Some(format!(
                    "{}   {}   {}",
                    plain(to.x, 2),
                    plain(to.y, 2),
                    plain(to.z, 2)
                ))
            }
            Handle::Ring(i) => {
                let mut turned =
                    (view::angle(i, at, d.turn, now) - view::angle(i, at, d.turn, d.grab)) * slow;
                turned = (turned + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                if snap {
                    turned = (turned.to_degrees() / SNAP_TURN).round() * SNAP_TURN.to_radians();
                }
                let q = Quat::from_axis_angle(d.turn * Vec3::AXES[i], turned);
                for o in &d.start {
                    let to = at + q * (o.pos() - at);
                    doc.edit_live(Object {
                        position: to.to_array(),
                        rotation: view::degrees(q * o.quat()),
                        ..o.clone()
                    });
                }
                Some(format!("{}°", plain(turned.to_degrees(), 1)))
            }
            Handle::Side(i) => {
                let axis = d.turn * Vec3::AXES[i];
                let by = (now - d.grab).dot(axis) * slow;
                let mut first = None;
                for o in &d.start {
                    let mut size = o.size;
                    size[i] = (size[i] + by).max(0.01);
                    if snap {
                        size[i] = ((size[i] / SNAP).round() * SNAP).max(SNAP);
                    }
                    // The side across from the handle stays where it is.
                    let to = o.pos() + o.quat() * Vec3::AXES[i] * (size[i] - o.size[i]) * 0.5;
                    first.get_or_insert(size);
                    doc.edit_live(Object {
                        size,
                        position: to.to_array(),
                        ..o.clone()
                    });
                }
                first.map(sizes)
            }
            Handle::All => {
                let way = (p - d.from).x - (p - d.from).y;
                let mut k = (way * 0.006 * slow).exp();
                if snap {
                    k = ((k * 10.0).round() / 10.0).max(0.1);
                }
                let mut first = None;
                for o in &d.start {
                    let size = o.size.map(|s| ((s * k) * 1000.0).round().max(5.0) / 1000.0);
                    let to = at + (o.pos() - at) * k;
                    first.get_or_insert(size);
                    doc.edit_live(Object {
                        size,
                        position: to.to_array(),
                        ..o.clone()
                    });
                }
                first.map(sizes)
            }
        }
    }

    // The shelf

    fn shelf(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(r));
        ui.set_clip_rect(r.intersect(ui.clip_rect()));
        let mut x = r.left() + 8.0;
        for (tab, name) in [
            (Shelf::Blocks, "Blocks"),
            (Shelf::Shapes, "Shapes"),
            (Shelf::Lights, "Lights"),
            (Shelf::Models, "Models"),
            (Shelf::Characters, "Characters"),
            (Shelf::Enemies, "Enemies"),
            (Shelf::Weapons, "Weapons"),
        ] {
            let on = self.scene.shelf == tab && self.scene.shelf_open;
            let g = look::galley(ui.painter(), name, 14.0, 550.0, c.ink, f32::INFINITY);
            let q = Rect::from_min_size(pos2(x, r.top() + 8.0), vec2(g.size().x + 26.0, 34.0));
            let a = look::tap(ui, name, q);
            let t = ui.ctx().animate_bool_with_time(a.id.with("on"), on, 0.12);
            let p = ui.painter();
            p.rect_filled(
                q,
                look::round(17.0),
                look::mix(c.fill.gamma_multiply(look::lit(ui, &a)), c.main, t),
            );
            p.galley_with_override_text_color(
                q.center() - g.size() * 0.5,
                g,
                look::mix(c.ink, c.on_main, t),
            );
            look::focus(p, &a, q, 17.0);
            if a.clicked() {
                // A second press folds the shelf away.
                self.scene.shelf_open = !(on && self.scene.shelf_open);
                self.scene.shelf = tab;
                self.scene.shelf_find.clear();
            }
            x = q.right() + 2.0;
        }
        // While it opens there is no room for cards yet.
        if r.height() < 110.0 {
            return;
        }
        let find = Rect::from_min_max(
            pos2((r.right() - 170.0).max(x + 8.0), r.top() + 8.0),
            pos2(r.right() - 10.0, r.top() + 42.0),
        );
        if find.width() > 90.0
            && !matches!(
                self.scene.shelf,
                Shelf::Shapes | Shelf::Lights | Shelf::Enemies | Shelf::Weapons
            )
        {
            w::field(
                ui,
                &c,
                find,
                &mut self.scene.shelf_find,
                "Find",
                Some(icon::SEARCH),
            );
        }
        let words = self.scene.shelf_find.trim().to_lowercase();
        let mut top = r.top() + 50.0;
        if self.scene.shelf == Shelf::Blocks {
            self.themes(
                ui,
                Rect::from_min_size(pos2(r.left() + 10.0, top), vec2(r.width() - 20.0, 30.0)),
            );
            top += 36.0;
        }
        let fits = |name: &str| words.is_empty() || name.replace('-', " ").contains(&words);
        let all: Vec<(Thing, String, &str)> = match self.scene.shelf {
            Shelf::Shapes => Shape::ALL
                .into_iter()
                .filter(|s| !matches!(s, Shape::None | Shape::Model))
                .map(|s| (Thing::Shape(s), s.label().to_string(), shape_of(s)))
                .collect(),
            Shelf::Lights => vec![
                (
                    Thing::Light(LightKind::Point),
                    "All around".into(),
                    icon::SUN,
                ),
                (Thing::Light(LightKind::Spot), "Lamp".into(), icon::LAMP),
            ],
            Shelf::Blocks => {
                let theme = self.scene.theme;
                crate::kit::all()
                    .filter(|b| {
                        !b.theme.is_empty()
                            && (theme.is_none_or(|t| t == b.theme) || !words.is_empty())
                            && (fits(b.name) || b.about.to_lowercase().contains(&words))
                    })
                    .map(|b| {
                        (
                            Thing::Model(crate::kit::model_name(b.name, 1)),
                            spoken(b.name),
                            icon::BLOCKS,
                        )
                    })
                    .collect()
            }
            Shelf::Models => doc
                .model_files()
                .into_iter()
                .filter(|m| !m.starts_with(character::PREFIX) && fits(m))
                .map(|m| (Thing::Model(m.clone()), spoken(&m), icon::CUBE))
                .collect(),
            Shelf::Characters => doc
                .model_files()
                .into_iter()
                .filter(|m| m.starts_with(character::PREFIX) && fits(m))
                .map(|m| (Thing::Model(m.clone()), spoken(&m), icon::PEOPLE))
                .collect(),
            Shelf::Enemies => foes::KINDS
                .iter()
                .enumerate()
                .map(|(i, k)| (Thing::Enemy(i), k.label.to_string(), icon::PEOPLE))
                .collect(),
            Shelf::Weapons => crate::arms::ALL
                .iter()
                .map(|a| (Thing::Weapon(a), spoken(a.name), icon::FRAME))
                .collect(),
        };
        let held = if self.scene.shelf == Shelf::Weapons {
            crate::arms::held(&doc.scene)
        } else {
            vec![]
        };
        let first = match self.scene.shelf {
            Shelf::Models => Some(("Import", icon::IMPORT)),
            Shelf::Characters => Some(("New", icon::PLUS)),
            _ => None,
        };
        let place = Rect::from_min_max(pos2(r.left() + 10.0, top), r.max - vec2(10.0, 8.0));
        // While it folds, there is no room for cards for a moment.
        if place.height() < 24.0 {
            return;
        }
        let (wide, step) = (102.0, 110.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            // The wheel goes sideways here.
            if ui.rect_contains_pointer(place) {
                ui.input_mut(|i| {
                    let d = i.smooth_scroll_delta;
                    if d.x == 0.0 {
                        i.smooth_scroll_delta = vec2(d.y, 0.0);
                    }
                });
            }
            ScrollArea::horizontal().id_salt(("shelf", self.scene.shelf as u8, self.scene.theme)).auto_shrink(false).show(ui, |ui| {
                let more = first.is_some() as usize;
                let (whole, _) = ui.allocate_exact_size(vec2((all.len() + more) as f32 * step, place.height()), Sense::hover());
                if let Some((name, path)) = first
                    && w::card(ui, &c, Rect::from_min_size(whole.min, vec2(wide, place.height())), name, None, path, false, Sense::click()).clicked()
                {
                    if name == "New" {
                        match self.new_character(doc) {
                            Ok(()) => self.next_desk = Some(Desk::Characters),
                            Err(e) => actions.push(Action::Note(e)),
                        }
                    } else {
                        actions.push(Action::Choose { folder: false });
                    }
                }
                for (i, (thing, name, path)) in all.iter().enumerate() {
                    let q = Rect::from_min_size(whole.min + vec2((i + more) as f32 * step, 0.0), vec2(wide, place.height()));
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let picture = match thing {
                        Thing::Model(m) => self.picture_of(ui, doc, m),
                        Thing::Enemy(i) => self.picture_of(ui, doc, &foes::KINDS[*i].model()),
                        Thing::Weapon(a) => self.picture_of(ui, doc, &a.model()),
                        _ => None,
                    };
                    let on = matches!(thing, Thing::Weapon(a) if held.iter().any(|h| h == a.name));
                    let a = w::card(ui, &c, q, name, picture, path, on, Sense::click_and_drag());
                    if a.clicked() {
                        let done = match thing {
                            Thing::Weapon(a) if a.can_be_held() => self.hold(doc, a, !on),
                            _ => self.put(doc, thing, None),
                        };
                        if let Err(e) = done {
                            actions.push(Action::Note(e));
                        }
                    }
                    if a.drag_started() {
                        self.scene.carry = Some((thing.clone(), name.clone()));
                    }
                    a.on_hover_text(match thing {
                        Thing::Enemy(i) => foes::KINDS[*i].about.to_string(),
                        Thing::Weapon(a) if on => format!("{}. The player carries it. Press to take it away", a.about),
                        Thing::Weapon(a) if a.can_be_held() => format!("{}. Press to give it to the player, or pull it into the view to lay it down", a.about),
                        Thing::Weapon(a) => format!("{}. Press to add it, or pull it into the view", a.about),
                        _ => "Press to add it, or pull it into the view".into(),
                    });
                }
                if all.is_empty() && first.is_none() {
                    look::text(ui.painter(), whole.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "Nothing is called that", 14.0, 450.0, c.muted);
                }
            });
        });
    }

    /// Chips to see only one kind of block.
    fn themes(&mut self, ui: &mut Ui, r: Rect) {
        let c = self.colours;
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ScrollArea::horizontal()
                .id_salt("themes")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for t in std::iter::once(None)
                            .chain(super::blocks::themes().into_iter().map(Some))
                        {
                            if chip(
                                ui,
                                &c,
                                &t.map_or("All".into(), spoken),
                                self.scene.theme == t,
                            ) {
                                self.scene.theme = t;
                            }
                        }
                    });
                });
        });
    }

    fn put(&mut self, doc: &mut Doc, thing: &Thing, at: Option<Vec3>) -> Result<(), String> {
        match thing {
            Thing::Model(name) => self.add_model(doc, name.clone(), at),
            Thing::Enemy(i) => self.add_enemy(doc, &foes::KINDS[*i], at),
            Thing::Weapon(a) => self.add_model(doc, a.model(), at),
            Thing::Shape(shape) => self.add(
                doc,
                Object {
                    name: shape.label().into(),
                    shape: *shape,
                    ..Default::default()
                },
                at,
            ),
            Thing::Light(kind) => {
                let light = Light {
                    kind: *kind,
                    ..Default::default()
                };
                let name = if *kind == LightKind::Spot {
                    "Lamp"
                } else {
                    "Light"
                };
                self.add(
                    doc,
                    Object {
                        name: name.into(),
                        shape: Shape::None,
                        solid: false,
                        size: [0.3; 3],
                        light: Some(light),
                        ..Default::default()
                    },
                    at,
                )
            }
        }
    }

    /// Give a weapon to the player, or take it away. They are held in first person.
    pub(super) fn hold(
        &mut self,
        doc: &mut Doc,
        arm: &'static crate::arms::Arm,
        on: bool,
    ) -> Result<(), String> {
        let op = crate::arms::with(&doc.scene, arm, on);
        doc.load_for(std::slice::from_ref(&op))?;
        doc.edit(|scene, library| {
            crate::arms::change(scene, &op, library)?;
            if on {
                scene.player.kind = crate::scene::PlayerKind::FirstPerson;
            }
            Ok(())
        })
    }

    /// Pull a card into the view and let it go there.
    fn drop_thing(&mut self, ui: &mut Ui, middle: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let Some((thing, name)) = self.scene.carry.clone() else {
            return;
        };
        let Some(p) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let over = middle.contains(p);
        let lens = Lens {
            view: self.view(),
            rect: self.view,
        };
        let at = view::ground(doc, &lens.ray(p));
        let layer = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            ui.scope_id().with("carry"),
        ));
        if over {
            // A ring on the ground shows where it will stand.
            let around: Option<Vec<Pos2>> = (0..=40)
                .map(|i| (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos())
                .map(|(s, c)| lens.point(at + Vec3::new(c, 0.02, s) * 0.5))
                .collect();
            if let Some(points) = around {
                layer.add(egui::Shape::line(points, Stroke::new(3.0, look::ORANGE)));
            }
        }
        let c = self.colours;
        let g = look::galley(&layer, &name, 14.0, 600.0, c.on_main, f32::INFINITY);
        let q = Rect::from_min_size(p + vec2(14.0, 10.0), g.size() + vec2(26.0, 16.0));
        look::shadow(&layer, &c, q, 17.0, 8, 24, 0.25);
        layer.rect_filled(q, look::round(17.0), c.main);
        layer.galley(q.min + vec2(13.0, 8.0), g, c.on_main);
        ui.ctx().set_cursor_icon(if over {
            CursorIcon::Grabbing
        } else {
            CursorIcon::NoDrop
        });
        if !ui.input(|i| i.pointer.primary_down()) {
            self.scene.carry = None;
            if over && let Err(e) = self.put(doc, &thing, Some(at)) {
                actions.push(Action::Note(e));
            }
        }
    }

    // Settings

    fn settings(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::float(ui, &c, r, 24.0);
        match doc.selected.and_then(|id| doc.scene.get(id)).cloned() {
            Some(o) => self.object_settings(ui, r, doc, o),
            None => w::column(ui, "scene settings", r.shrink2(vec2(12.0, 10.0)), |ui| {
                self.scene_settings(ui, doc, actions)
            }),
        }
    }

    fn object_settings(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc, old: Object) {
        let c = self.colours;
        let mut o = old.clone();
        let y = r.top() + 34.0;
        look::tile(
            ui.painter(),
            &c,
            Rect::from_center_size(pos2(r.left() + 34.0, y), Vec2::splat(42.0)),
            shape_icon(&o),
            look::HOT,
        );
        ui.push_id(o.id, |ui| {
            w::field(
                ui,
                &Palette { fill: c.panel, ..c },
                Rect::from_min_max(
                    pos2(r.left() + 56.0, y - 19.0),
                    pos2(r.right() - 116.0, y + 19.0),
                ),
                &mut o.name,
                "Name",
                None,
            )
        });
        let at = |i: f32| pos2(r.right() - 26.0 - i * 36.0, y);
        let trash = w::tool(ui, &c, at(0.0), "Delete", "Del", icon::TRASH, false);
        let copy = w::tool(ui, &c, at(1.0), "Duplicate", "Ctrl D", icon::COPY, false);
        if w::tool(ui, &c, at(2.0), "Go there", "F", icon::EYE, false) {
            self.go_near(doc);
        }
        if trash || copy {
            return if trash {
                self.delete(doc)
            } else {
                self.duplicate(doc)
            };
        }
        if !self.scene.more.is_empty() {
            let words = format!(
                "{} objects are selected. The handles move them all, and these settings are for this one.",
                self.scene.more.len() + 1
            );
            look::lines(
                ui.painter(),
                pos2(r.left() + 18.0, r.top() + 64.0),
                Align2::LEFT_TOP,
                &words,
                13.0,
                450.0,
                w::warm(&c),
                r.width() - 36.0,
            );
        }
        let top = if self.scene.more.is_empty() {
            64.0
        } else {
            104.0
        };
        let place = Rect::from_min_max(
            pos2(r.left() + 12.0, r.top() + top),
            r.max - vec2(10.0, 10.0),
        );
        w::column(ui, "object settings", place, |ui| {
            ui.push_id(old.id, |ui| {
                if let Some(m) = o.model.clone().filter(|m| m.starts_with(character::PREFIX))
                    && w::wide(
                        ui,
                        &c,
                        "Change this character",
                        Some(icon::PEOPLE),
                        Kind::Main,
                    )
                {
                    // One that comes with the engine gets a file in the project, to be changed there.
                    if !doc.model_files().contains(&m) {
                        let _ = doc.make_character(&m, &serde_json::Value::Null, None);
                    }
                    self.characters.choose(m);
                    self.next_desk = Some(Desk::Characters);
                }
                let fights = foes::is(&o);
                if fights {
                    self.fight(ui, doc, &mut o);
                }
                w::section(ui, &c, "Place", icon::MOVE, true, |ui| {
                    w::triple(ui, &c, "Position", &mut o.position, 0.01, -9999.0);
                    w::triple(ui, &c, "Turn in degrees", &mut o.rotation, 0.5, -9999.0);
                    w::triple(ui, &c, "Size in metres", &mut o.size, 0.01, 0.005);
                });
                if o.shape != Shape::None {
                    w::section(ui, &c, "Look", icon::LOOK, true, |ui| {
                        object_look(ui, &c, doc, &mut o)
                    });
                }
                if !fights && doc.library.rig(&o).is_some() {
                    self.fight(ui, doc, &mut o);
                }
                w::section(ui, &c, "Light", icon::LAMP, o.light.is_some(), |ui| {
                    object_light(ui, &c, doc, &mut o)
                });
                w::section(
                    ui,
                    &c,
                    "Visual effect",
                    icon::SPARK,
                    o.effect.is_some(),
                    |ui| {
                        if super::effects::object_effect(ui, &c, doc, &mut o)
                            && let Some(name) = o.effect.clone()
                        {
                            self.open_effect(&name);
                            self.next_desk = Some(Desk::Effects);
                        }
                    },
                );
                w::section(ui, &c, "In the game", icon::GAMES, true, |ui| {
                    w::switch(
                        ui,
                        &c,
                        "Solid",
                        "The player and loose objects can't pass through it",
                        &mut o.solid,
                    );
                    if o.solid {
                        w::switch(
                            ui,
                            &c,
                            "Loose",
                            "It can be pushed and falls",
                            &mut o.dynamic,
                        );
                    }
                    w::switch(
                        ui,
                        &c,
                        "Visible",
                        "Turn it off for invisible walls and zones",
                        &mut o.visible,
                    );
                    w::switch(
                        ui,
                        &c,
                        "Locked",
                        "Can't be picked by clicking in the view",
                        &mut o.locked,
                    );
                    script(
                        ui,
                        &c,
                        "Script",
                        "What it does while playing. Scripts are files in the scripts folder",
                        &mut o.script,
                        doc,
                    );
                });
            });
        });
        if o != old {
            doc.edit_live(o);
        }
    }

    fn scene_settings(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        w::title(ui, &c, "The whole scene");
        w::about(
            ui,
            &c,
            "Press an object in the view or in the list to change it. Here is what belongs to all of them.",
        );
        let mut name = doc.scene.name.clone();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
        if w::field(ui, &c, r, &mut name, "Name of the scene", None).changed() {
            doc.rename(name);
        }
        ui.add_space(4.0);
        if w::wide(ui, &c, "Change its look", Some(icon::LOOK), Kind::Main) {
            self.next_desk = Some(Desk::Looks);
        }
        w::section(ui, &c, "Player", icon::GAMES, true, |ui| {
            player(ui, &c, doc)
        });
        w::section(ui, &c, "Sound", icon::MUSIC, false, |ui| sound(ui, &c, doc));
        w::section(ui, &c, "Discord", icon::PEOPLE, false, |ui| {
            discord(ui, &c, doc, actions)
        });
    }
}

fn sizes(s: [f32; 3]) -> String {
    format!(
        "{} x {} x {} m",
        plain(s[0], 2),
        plain(s[1], 2),
        plain(s[2], 2)
    )
}

fn shape_of(s: Shape) -> &'static str {
    match s {
        Shape::None => icon::LAMP,
        Shape::Box => icon::CUBE,
        Shape::Sphere => icon::BALL,
        Shape::Cylinder => icon::TUBE,
        Shape::Crystal => icon::GEM,
        Shape::Rock => icon::ROCK,
        Shape::Model => icon::BLOCKS,
    }
}

fn shape_icon(o: &Object) -> &'static str {
    if o.model
        .as_deref()
        .is_some_and(|m| m.starts_with(character::PREFIX))
    {
        icon::PEOPLE
    } else {
        shape_of(o.shape)
    }
}

/// A small word to press, for choosing what to see.
pub fn chip(ui: &mut Ui, c: &Palette, words: &str, on: bool) -> bool {
    let g = look::galley(ui.painter(), words, 13.0, 500.0, c.ink, f32::INFINITY);
    let (q, _) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 28.0), Sense::hover());
    let a = look::tap(ui, words, q);
    let p = ui.painter();
    p.rect_filled(
        q,
        look::round(14.0),
        if on {
            look::ORANGE.gamma_multiply(0.2)
        } else {
            look::hover(c, c.fill, look::lit(ui, &a))
        },
    );
    if on {
        p.rect_stroke(
            q,
            look::round(14.0),
            Stroke::new(1.5, look::ORANGE),
            StrokeKind::Inside,
        );
    }
    p.galley(q.center() - g.size() * 0.5, g, c.ink);
    look::focus(p, &a, q, 14.0);
    a.clicked()
}

fn object_look(ui: &mut Ui, c: &Palette, doc: &Doc, o: &mut Object) {
    if o.shape == Shape::Model {
        w::about(
            ui,
            c,
            &format!("The model {}", o.model.as_deref().unwrap_or("none")),
        );
    } else {
        let all: Vec<(Shape, &str)> = Shape::ALL
            .into_iter()
            .filter(|s| !matches!(s, Shape::None | Shape::Model))
            .map(|s| (s, s.label()))
            .collect();
        w::choice(ui, c, "Shape", &mut o.shape, &all);
        let own = doc.material_files();
        let all: Vec<(String, String)> = Material::ALL
            .into_iter()
            .map(|m| (m.label().to_string(), String::new()))
            .chain(
                own.iter()
                    .map(|m| (m.clone(), "From the pictures of this project".into())),
            )
            .collect();
        let now = o.surface.clone().unwrap_or(o.material.label().into());
        if let Some(i) = w::list(ui, c, "Material", "What it is made of", &now, &all) {
            match Material::ALL.get(i) {
                Some(m) => (o.material, o.surface) = (*m, None),
                None => o.surface = own.get(i - Material::ALL.len()).cloned(),
            }
        }
    }
    if let Some(r) = doc.library.rig(o) {
        let mut all = vec![
            (
                "By itself".to_string(),
                "Stands, walks, runs and jumps as it is moved".to_string(),
            ),
            ("None".into(), String::new()),
        ];
        all.extend(
            r.names()
                .into_iter()
                .map(|n| (n.to_string(), String::new())),
        );
        let now = o.animation.clone().map_or("By itself".into(), |a| {
            if a == "none" { "None".into() } else { a }
        });
        if let Some(i) = w::list(
            ui,
            c,
            "Animation",
            "To add more, drop animation files for the same skeleton on this window",
            &now,
            &all,
        ) {
            o.animation = match i {
                0 => None,
                1 => Some("none".into()),
                _ => Some(all[i].0.clone()),
            };
        }
    }
    w::maybe(
        ui,
        c,
        "Own colour",
        "Otherwise it has the colour of its material",
        &mut o.tint,
        Rgb::hex(0xb3b2b0),
    );
    if matches!(o.material, Material::EmberBasalt | Material::Glowing)
        && o.surface.is_none()
        && o.shape != Shape::Model
    {
        if o.material == Material::EmberBasalt {
            let all: Vec<(String, String)> = doc
                .style
                .elements
                .iter()
                .map(|e| (e.name.clone(), String::new()))
                .collect();
            if let Some(i) = w::list(
                ui,
                c,
                "Element",
                "The colours that glow in it",
                &o.element.clone(),
                &all,
            ) {
                o.element = all[i].0.clone();
            }
        }
        w::slider(ui, c, "Glow", "", &mut o.glow, (0.0, 3.0), "", Some(1.0));
    } else if o.shape == Shape::Model && o.glow > 0.0
        || o.shape == Shape::Model && doc.library.rig(o).is_none()
    {
        w::slider(
            ui,
            c,
            "Glow",
            "How strongly its own lamps and glowing parts shine",
            &mut o.glow,
            (0.0, 3.0),
            "",
            Some(1.0),
        );
    }
}

fn object_light(ui: &mut Ui, c: &Palette, doc: &Doc, o: &mut Object) {
    let mut lit = o.light.is_some();
    w::switch(ui, c, "Gives light", "", &mut lit);
    if !lit {
        o.light = None;
        return;
    }
    let l = o.light.get_or_insert_default();
    w::choice(
        ui,
        c,
        "",
        &mut l.kind,
        &[(LightKind::Point, "All around"), (LightKind::Spot, "Lamp")],
    );
    let mut all = vec![("Its own".to_string(), String::new())];
    all.extend(
        doc.style
            .elements
            .iter()
            .map(|e| (e.name.clone(), String::new())),
    );
    if let Some(i) = w::list(
        ui,
        c,
        "Colour from",
        "An element of the style guide, or a colour of its own",
        l.element.as_deref().unwrap_or("Its own"),
        &all,
    ) {
        l.element = (i > 0).then(|| all[i].0.clone());
    }
    if l.element.is_none() {
        w::color(ui, c, "Colour", "", &mut l.color);
    }
    w::amount(
        ui,
        c,
        "Strength",
        "",
        &mut l.intensity,
        0.2,
        (0.0, 9999.0),
        "",
    );
    w::amount(
        ui,
        c,
        "Reach",
        "How far its light goes",
        &mut l.range,
        0.1,
        (0.1, 1000.0),
        " m",
    );
    if l.kind == LightKind::Spot {
        w::slider(ui, c, "Opening", "", &mut l.angle, (5.0, 160.0), "°", None);
        w::switch(
            ui,
            c,
            "Shadows",
            "One lamp in the scene can cast shadows",
            &mut l.shadows,
        );
    }
    w::switch(
        ui,
        c,
        "Bounces",
        "Off for short flashes and lamps that fly around, which makes them cheaper",
        &mut l.bounce,
    );
}

/// Choose one of the project's scripts, or none.
fn script(ui: &mut Ui, c: &Palette, name: &str, hint: &str, value: &mut Option<String>, doc: &Doc) {
    let all: Vec<(String, String)> = std::iter::once("None".to_string())
        .chain(doc.script_files())
        .map(|n| (n, String::new()))
        .collect();
    if let Some(i) = w::list(ui, c, name, hint, value.as_deref().unwrap_or("None"), &all) {
        *value = (i > 0).then(|| all[i].0.clone());
    }
}

fn player(ui: &mut Ui, c: &Palette, doc: &mut Doc) {
    let (mut p, mut scripts) = (doc.scene.player.clone(), doc.scene.scripts.clone());
    let all: Vec<(PlayerKind, &str)> = PlayerKind::ALL
        .into_iter()
        .map(|k| (k, k.label()))
        .collect();
    w::choice(ui, c, "Camera", &mut p.kind, &all);
    if p.kind != PlayerKind::None {
        let usual = crate::scene::PlayerSettings::default();
        w::slider(
            ui,
            c,
            "Walks",
            "",
            &mut p.walk_speed,
            (0.0, 20.0),
            " m/s",
            Some(usual.walk_speed),
        );
        w::slider(
            ui,
            c,
            "Runs",
            "",
            &mut p.run_speed,
            (0.0, 30.0),
            " m/s",
            Some(usual.run_speed),
        );
        w::slider(
            ui,
            c,
            "Jumps",
            "0 means no jumping",
            &mut p.jump_height,
            (0.0, 10.0),
            " m",
            Some(usual.jump_height),
        );
        let mut jumps = p.jumps as f32;
        w::amount(
            ui,
            c,
            "Jumps in a row",
            "2 is a double jump",
            &mut jumps,
            0.1,
            (0.0, 100.0),
            "",
        );
        p.jumps = jumps.round() as u32;
        w::slider(
            ui,
            c,
            "Steers in the air",
            "",
            &mut p.air_control,
            (0.0, 1.0),
            "",
            Some(usual.air_control),
        );
        w::slider(
            ui,
            c,
            "Camera motion",
            "Bobbing, dipping on landing and leaning. 0 is perfectly still",
            &mut p.camera_motion,
            (0.0, 2.0),
            "",
            Some(usual.camera_motion),
        );
        w::amount(ui, c, "Height", "", &mut p.height, 0.01, (0.2, 20.0), " m");
    }
    if !matches!(p.kind, PlayerKind::None | PlayerKind::FirstPerson) {
        w::slider(
            ui,
            c,
            "Distance",
            "How far the camera is from the player",
            &mut p.camera_distance,
            (0.5, 50.0),
            " m",
            Some(4.5),
        );
    }
    if p.kind == PlayerKind::TopDown {
        w::slider(
            ui,
            c,
            "Tilt",
            "90 looks straight down",
            &mut p.camera_tilt,
            (10.0, 90.0),
            "°",
            Some(60.0),
        );
    }
    w::slider(
        ui,
        c,
        "Field of view",
        "",
        &mut p.fov,
        (10.0, 130.0),
        "°",
        Some(72.0),
    );
    let old = scripts.first().cloned();
    let mut first = old.clone();
    script(
        ui,
        c,
        "Game script",
        "Runs for the whole scene. Scripts are files in the scripts folder",
        &mut first,
        doc,
    );
    if first != old {
        scripts.splice(..scripts.len().min(1), first);
    }
    let mut feet = doc.scene.feet;
    if w::switch(
        ui,
        c,
        "Feet fit the ground",
        "Characters set their feet on stairs and slopes as they are. It costs a little time for everybody who is near",
        &mut feet,
    ) {
        doc.edit_feet(feet);
    }
    if p != doc.scene.player || scripts != doc.scene.scripts {
        doc.edit_rules(p, scripts);
    }
}

fn sound(ui: &mut Ui, c: &Palette, doc: &mut Doc) {
    let mut s = doc.scene.sound.clone();
    w::slider(
        ui,
        c,
        "Volume",
        "Of everything together",
        &mut s.volume,
        (0.0, 2.0),
        "",
        Some(1.0),
    );
    let folder = doc.sounds();
    let files = crate::audio::files(&folder).into_iter().map(|f| f.0);
    let all: Vec<(String, String)> = std::iter::once("none".to_string())
        .chain(crate::studio::names(&folder))
        .chain(files)
        .map(|n| (n, String::new()))
        .collect();
    if let Some(i) = w::list(
        ui,
        c,
        "Music",
        "A piece from the music page, or a sound file of the project",
        if s.music.is_empty() { "none" } else { &s.music },
        &all,
    ) {
        s.music = all[i].0.clone();
    }
    w::slider(
        ui,
        c,
        "Music volume",
        "",
        &mut s.music_volume,
        (0.0, 2.0),
        "",
        Some(1.0),
    );
    let all: Vec<(String, String)> = ["auto", "none"]
        .into_iter()
        .chain(
            crate::sound::SOUNDS
                .iter()
                .filter(|x| x.endless)
                .map(|x| x.name),
        )
        .map(|n| (n.to_string(), String::new()))
        .collect();
    if let Some(i) = w::list(
        ui,
        c,
        "Around",
        "What can always be heard. Auto fits the weather",
        &s.ambience,
        &all,
    ) {
        s.ambience = all[i].0.clone();
    }
    w::switch(ui, c, "Steps and jumps", "", &mut s.movement);
    w::switch(ui, c, "Falling objects", "", &mut s.impacts);
    if s != doc.scene.sound {
        doc.edit_sound(s);
    }
}

fn discord(ui: &mut Ui, c: &Palette, doc: &mut Doc, actions: &mut Vec<Action>) {
    let id = ui.scope_id().with("discord draft");
    let mut d = ui
        .data(|m| m.get_temp(id))
        .unwrap_or_else(|| doc.discord.clone());
    w::about(
        ui,
        c,
        "Friends see the game while you play it here. Scripts decide what it says.",
    );
    let mut done = false;
    for (name, hint, value) in [
        (
            "Application id",
            "The long number of your game's application on discord.com/developers/applications",
            &mut d.application_id,
        ),
        (
            "Picture",
            "The name of a picture you uploaded there, under Rich Presence, Art Assets",
            &mut d.image,
        ),
        (
            "Picture text",
            "Shown when pointing at the picture",
            &mut d.image_text,
        ),
    ] {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
        let a = w::field(ui, c, r, value, name, None);
        done |= a.lost_focus();
        a.on_hover_text(hint);
    }
    done |= w::switch(
        ui,
        c,
        "Invites can start the game",
        "Tells Windows about this game the next time it is played, for your user only",
        &mut d.start_from_invites,
    );
    let checked = d.clone().checked();
    if let Err(e) = &checked {
        w::about(ui, c, e);
    }
    if done
        && d != doc.discord
        && let Ok(new) = checked
    {
        match new.save(&doc.root) {
            Ok(()) => doc.discord = new,
            Err(e) => actions.push(Action::Note(e)),
        }
    }
    ui.data_mut(|m| {
        if d == doc.discord {
            m.remove::<crate::discord::Settings>(id);
        } else {
            m.insert_temp(id, d);
        }
    });
}

/// How fast it runs, with everything about that behind it.
pub fn speed(ui: &mut Ui, c: &Palette, at: Pos2, f: &Facts, actions: &mut Vec<Action>) {
    let g = look::galley(
        ui.painter(),
        &format!("{:.0} FPS", f.stats.fps_average),
        14.0,
        600.0,
        c.ink,
        f32::INFINITY,
    );
    let q = look::galley(
        ui.painter(),
        f.quality.label(),
        14.0,
        450.0,
        c.muted,
        f32::INFINITY,
    );
    let r = Rect::from_min_size(at, vec2(g.size().x + q.size().x + 66.0, 40.0));
    let a = look::tap(ui, "Speed and quality", r);
    let p = ui.painter();
    look::shadow(p, c, r, 20.0, 10, 30, 0.14);
    p.rect_filled(
        r,
        look::round(20.0),
        look::hover(c, c.panel, look::lit(ui, &a)),
    );
    look::icon(
        p,
        icon::SPEED,
        pos2(r.left() + 21.0, r.center().y),
        18.0,
        1.9,
        look::ORANGE,
    );
    let x = r.left() + 38.0;
    let w0 = g.size().x;
    p.galley(pos2(x, r.center().y - g.size().y * 0.5), g, c.ink);
    p.galley(
        pos2(x + w0 + 10.0, r.center().y - q.size().y * 0.5),
        q,
        c.muted,
    );
    look::focus(p, &a, r, 20.0);
    w::menu(c, &a, 330.0, |ui| {
        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(vec2(330.0, 54.0), Sense::hover());
        let numbers = [
            (format!("{:.0}", f.stats.fps_average), "FPS here"),
            (format!("{:.1}", f.stats.cpu_ms), "ms processor"),
            (format!("{:.1}", f.gpu.total()), "ms graphics"),
        ];
        for (i, (n, name)) in numbers.iter().enumerate() {
            let x = r.left() + 6.0 + i as f32 * 110.0;
            look::text(
                ui.painter(),
                pos2(x, r.top()),
                Align2::LEFT_TOP,
                n,
                24.0,
                600.0,
                c.ink,
            );
            look::text(
                ui.painter(),
                pos2(x, r.bottom()),
                Align2::LEFT_BOTTOM,
                name,
                12.5,
                400.0,
                c.muted,
            );
        }
        let (r, _) = ui.allocate_exact_size(vec2(330.0, 56.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, look::round(12.0), c.fill);
        let times: Vec<f32> = f.perf.recent(200).collect();
        let top = times.iter().copied().fold(8.0, f32::max);
        let points: Vec<Pos2> = times
            .iter()
            .enumerate()
            .map(|(i, t)| {
                pos2(
                    r.left() + i as f32 * r.width() / 199.0,
                    r.bottom() - 6.0 - t / top * (r.height() - 14.0),
                )
            })
            .collect();
        p.add(egui::Shape::line(points, Stroke::new(1.5, look::ORANGE)));
        w::about(
            ui,
            c,
            &format!(
                "Frame times, up to {top:.0} ms. {} draw calls and {:.1} million triangles on {}. The editor holds back, and playing runs free.",
                f.draw_calls,
                f.triangles as f32 / 1e6,
                f.adapter
            ),
        );
        let mut quality = f.quality;
        if w::choice(
            ui,
            c,
            "Quality",
            &mut quality,
            &Quality::ALL.map(|q| (q, q.label())),
        ) {
            actions.push(Action::Quality(quality));
        }
        let mut upscale = f.upscale;
        let all: Vec<(String, String)> = Upscale::ALL
            .iter()
            .map(|u| (u.label().to_string(), String::new()))
            .collect();
        if let Some(i) = w::list(
            ui,
            c,
            "Upscaling",
            "Draw the scene smaller and build the full picture from several frames",
            upscale.label(),
            &all,
        ) {
            upscale = Upscale::ALL[i];
            actions.push(Action::Upscale(upscale));
        }
        if let Some(mut on) = f.dlss
            && w::switch(
                ui,
                c,
                "DLSS",
                "NVIDIA's network does the upscaling. Calmer and sharper than the engine's own way, but slower",
                &mut on,
            )
        {
            actions.push(Action::Dlss(on));
        }
        if let Some(mut mode) = f.reflex
            && w::choice(
                ui,
                c,
                "Reflex, for less delay between the mouse and the picture",
                &mut mode,
                &Reflex::ALL.map(|m| (m, m.label())),
            )
        {
            actions.push(Action::Reflex(mode));
        }
        if let Some(mut on) = f.rays
            && w::switch(
                ui,
                c,
                "Ray tracing",
                "Exact shadows and reflections. Needs much more of the graphics card",
                &mut on,
            )
        {
            actions.push(Action::Rays(on));
        }
    });
}

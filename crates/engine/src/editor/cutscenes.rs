//! The page for cutscenes: the picture of one, a timeline with everything that happens in it, and the settings of what is chosen.

use super::view::{self, Handle, Lens, Tool};
use super::widgets::{self as w, Kind, Palette, icon, look, plain};
use super::{Action, Editor, Facts, history};
use crate::cutscene::{
    Act, Actor, Cutscene, Event, Mood, Noise, Preview, Shot, Stand, Timed, Way, Words, path,
};
use crate::doc::Doc;
use crate::render::View;
use crate::rig::Rig;
use crate::scene::{Object, Scene};
use egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use glam::{Quat, Vec3};

/// A row of the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Camera,
    Path(usize),
    Acts(usize),
    Faces(usize),
    Words,
    Sounds,
    Events,
}

/// What the mouse does with the chosen thing in the timeline.
#[derive(Clone, Copy, PartialEq)]
enum Pull {
    /// It was taken so many seconds after its start.
    Move(f32),
    End,
    Time,
}

#[derive(Clone, Copy, PartialEq)]
enum Point {
    Eye,
    Target,
    Place,
}
struct Hold {
    point: Point,
    handle: Handle,
    start: Vec3,
    grab: Vec3,
}

#[derive(Default)]
pub struct Page {
    /// The open one.
    name: Option<String>,
    film: Option<Preview>,
    /// What the film was made from: everything but the cutscenes, and the revisions.
    base: Scene,
    seen: (u64, u64),
    time: f32,
    /// Go to this time.
    seek: Option<f32>,
    playing: bool,
    again: bool,
    /// Look from anywhere, and not through its camera.
    free: bool,
    chosen: Option<(Row, usize)>,
    pull: Option<Pull>,
    hold: Option<Hold>,
    /// An object that was clicked and takes no part yet.
    near: Option<u32>,
    zoom: f32,
    from: f32,
    down: f32,
}

const SIDE: f32 = 148.0;
const HIGH: f32 = 30.0;

fn base(doc: &Doc) -> Scene {
    Scene {
        cutscenes: vec![],
        ..doc.scene.clone()
    }
}

fn rig<'a>(doc: &'a Doc, id: u32) -> Option<&'a Rig> {
    doc.scene
        .get(id)
        .and_then(|o| doc.library.rig(o))
        .map(|r| &**r)
}
fn faces(doc: &Doc, id: u32) -> Vec<String> {
    let model = doc
        .scene
        .get(id)
        .and_then(|o| o.model.as_deref())
        .and_then(|m| doc.library.find(m));
    model.map_or(vec![], |m| doc.library.models[m].1.faces())
}
fn name_of(doc: &Doc, id: u32) -> String {
    doc.scene
        .get(id)
        .map_or_else(|| format!("Object {id} is gone"), |o| o.name.clone())
}
fn round(v: Vec3) -> [f32; 3] {
    v.to_array().map(|x| (x * 1000.0).round() / 1000.0)
}

fn rows(cut: &Cutscene, doc: &Doc) -> Vec<(Row, String, &'static str)> {
    let mut all = vec![(Row::Camera, "Camera".to_string(), icon::FILM)];
    for (i, a) in cut.actors.iter().enumerate() {
        all.push((Row::Path(i), name_of(doc, a.object), icon::MOVE));
        if rig(doc, a.object).is_some_and(|r| !r.clips.is_empty()) || !a.animations.is_empty() {
            all.push((Row::Acts(i), "Animations".into(), icon::BODY));
        }
        if !faces(doc, a.object).is_empty() || !a.faces.is_empty() {
            all.push((Row::Faces(i), "Faces".into(), icon::SMILE));
        }
    }
    all.extend([
        (Row::Words, "Words".into(), icon::SCRIPT),
        (Row::Sounds, "Sounds".into(), icon::MUSIC),
        (Row::Events, "Messages".into(), icon::SPARK),
    ]);
    all
}

/// Do something with the list behind a row, whatever it holds.
macro_rules! with_row {
    ($cut:expr, $row:expr, $list:ident => $do:expr) => {
        match $row {
            Row::Camera => {
                let $list = &mut $cut.camera;
                $do
            }
            Row::Path(a) => {
                let $list = &mut $cut.actors[a].path;
                $do
            }
            Row::Acts(a) => {
                let $list = &mut $cut.actors[a].animations;
                $do
            }
            Row::Faces(a) => {
                let $list = &mut $cut.actors[a].faces;
                $do
            }
            Row::Words => {
                let $list = &mut $cut.words;
                $do
            }
            Row::Sounds => {
                let $list = &mut $cut.sounds;
                $do
            }
            Row::Events => {
                let $list = &mut $cut.events;
                $do
            }
        }
    };
}

fn row_is_there(cut: &Cutscene, row: Row) -> bool {
    !matches!(row, Row::Path(a) | Row::Acts(a) | Row::Faces(a) if a >= cut.actors.len())
}

/// Start, length and words of everything in a row. Without a length it is a moment.
fn items(cut: &Cutscene, row: Row, doc: &Doc) -> Vec<(f32, f32, String)> {
    match row {
        Row::Camera => cut
            .camera
            .iter()
            .map(|s| (s.at, 0.0, String::new()))
            .collect(),
        Row::Path(a) => cut.actors[a]
            .path
            .iter()
            .map(|s| (s.at, 0.0, String::new()))
            .collect(),
        Row::Acts(a) => {
            let r = rig(doc, cut.actors[a].object);
            let long = |x: &Act| {
                if x.seconds > 0.0 {
                    x.seconds
                } else {
                    r.and_then(|r| r.find(&x.name).map(|c| r.clips[c].seconds))
                        .unwrap_or(1.0)
                }
            };
            cut.actors[a]
                .animations
                .iter()
                .map(|x| {
                    (
                        x.at,
                        long(x),
                        if x.name.is_empty() {
                            "as usual".into()
                        } else {
                            x.name.clone()
                        },
                    )
                })
                .collect()
        }
        Row::Faces(a) => cut.actors[a]
            .faces
            .iter()
            .map(|f| {
                (
                    f.at,
                    0.0,
                    if f.name.is_empty() {
                        "usual".into()
                    } else {
                        f.name.clone()
                    },
                )
            })
            .collect(),
        Row::Words => cut
            .words
            .iter()
            .map(|x| (x.at, x.seconds.max(0.05), x.text.clone()))
            .collect(),
        Row::Sounds => cut
            .sounds
            .iter()
            .map(|s| (s.at, 0.0, s.name.clone()))
            .collect(),
        Row::Events => cut
            .events
            .iter()
            .map(|e| {
                (
                    e.at,
                    0.0,
                    if e.send.is_empty() {
                        "nothing".into()
                    } else {
                        e.send.clone()
                    },
                )
            })
            .collect(),
    }
}

/// Put a row in order, and tell where one of its things went.
fn settle<T: Timed>(list: &mut [T], i: usize) -> usize {
    let Some(at) = list.get(i).map(Timed::at) else {
        return i;
    };
    let new = list
        .iter()
        .enumerate()
        .filter(|(k, x)| x.at() < at || x.at() == at && *k < i)
        .count();
    list.sort_by(|a, b| a.at().total_cmp(&b.at()));
    new
}

/// Where the picture is on the page. The panels stand around it.
pub(super) fn screen(body: Rect, empty: bool) -> Rect {
    if empty {
        body
    } else {
        Rect::from_min_max(body.min + vec2(240.0, 0.0), body.max - vec2(324.0, 262.0))
    }
}

impl Editor {
    /// Only there while the page is open.
    pub fn film(&self) -> Option<&Preview> {
        self.cutscenes.film.as_ref()
    }
    /// The view through the camera of the open cutscene, unless the person looks from somewhere else.
    pub(super) fn film_view(&self) -> Option<View> {
        self.film()
            .filter(|_| !self.cutscenes.free)
            .and_then(Preview::view)
    }
    pub(super) fn no_cutscenes(&self, doc: &Doc) -> bool {
        doc.scene.cutscenes.is_empty()
    }

    /// Keep the picture up to date with the scene, and let time go on.
    pub(super) fn step_film(&mut self, dt: f32, doc: &Doc) {
        if self.desk() != Some(railshot_front::home::Desk::Cutscenes) {
            self.cutscenes.film = None;
            return;
        }
        let p = &mut self.cutscenes;
        if p.name
            .as_ref()
            .is_none_or(|n| !doc.scene.cutscenes.iter().any(|c| c.name == *n))
        {
            p.name = doc.scene.cutscenes.first().map(|c| c.name.clone());
            (p.chosen, p.film, p.time, p.playing) = (None, None, 0.0, false);
        }
        let Some(cut) = p
            .name
            .as_ref()
            .and_then(|n| doc.scene.cutscenes.iter().find(|c| c.name == *n))
        else {
            p.film = None;
            return;
        };
        let now = (doc.revision, doc.assets_revision);
        if p.film.is_none() || p.seen != now {
            let kept = p.film.is_some() && p.seen.1 == now.1 && p.base == base(doc);
            match &mut p.film {
                Some(f) if kept => {
                    if *f.run.cut != *cut {
                        f.change(cut);
                    }
                }
                _ => {
                    p.base = base(doc);
                    p.film = Preview::new(&doc.scene, doc.library.clone(), &cut.name);
                    p.seek = Some(p.seek.unwrap_or(p.time));
                }
            }
            p.seen = now;
        }
        let Some(f) = &mut p.film else { return };
        if let Some(t) = p.seek.take() {
            f.seek(t);
        } else if p.playing && !f.play(dt) {
            if p.again {
                f.seek(0.0);
            } else {
                p.playing = false;
            }
        }
        p.time = f.run.time.min(cut.seconds);
    }

    /// Look from where the camera of the cutscene is, and go on from there freely.
    fn leave_camera(&mut self) {
        if let Some(v) = self.film_view() {
            self.glide = None;
            self.eye = v.eye;
            self.turn_to(v.rot * Vec3::NEG_Z);
        }
        self.cutscenes.free = true;
    }

    fn open_cutscene(&mut self, name: &str) {
        self.cutscenes = Page {
            name: Some(name.into()),
            again: self.cutscenes.again,
            zoom: 1.0,
            ..Default::default()
        };
    }

    fn new_cutscene(&mut self, doc: &mut Doc, actions: &mut Vec<Action>) {
        let taken = |n: &str| doc.scene.cutscenes.iter().any(|c| c.name == n);
        let name = (1..)
            .map(|i| {
                if i == 1 {
                    "intro".to_string()
                } else {
                    format!("cutscene {i}")
                }
            })
            .find(|n| !taken(n))
            .unwrap_or_default();
        // It begins with what the person sees now.
        let first = self.shot_from(doc, &self.free_view());
        let cut = Cutscene {
            name: name.clone(),
            start: doc.scene.cutscenes.is_empty(),
            camera: vec![first],
            ..Default::default()
        };
        match doc.edit(|s, _| {
            s.cutscenes.push(cut);
            Ok(())
        }) {
            Ok(()) => self.open_cutscene(&name),
            Err(e) => actions.push(Action::Note(e)),
        }
    }

    fn shot_from(&self, doc: &Doc, v: &View) -> Shot {
        let ray = view::Ray {
            from: v.eye,
            dir: v.rot * Vec3::NEG_Z,
        };
        let far = (view::ground(doc, &ray) - v.eye).length().clamp(1.0, 30.0);
        Shot {
            eye: round(v.eye),
            target: round(v.eye + ray.dir * far),
            fov: v.fov.to_degrees().round().clamp(5.0, 130.0),
            ..Default::default()
        }
    }

    /// Add the view of now as a camera key, or put it into the one that is there already.
    fn keep_view(&mut self, doc: &Doc, cut: &mut Cutscene) {
        let at = self.cutscenes.time;
        let v = self.film_view().unwrap_or_else(|| self.free_view());
        let new = Shot {
            at,
            ..self.shot_from(doc, &v)
        };
        let i = match cut.camera.iter().position(|s| (s.at - at).abs() < 0.04) {
            Some(i) => {
                let old = &mut cut.camera[i];
                (old.eye, old.target, old.look, old.fov) = (new.eye, new.target, None, new.fov);
                i
            }
            None => {
                cut.camera.push(new);
                settle(&mut cut.camera, usize::MAX);
                cut.camera.iter().position(|s| s.at == at).unwrap_or(0)
            }
        };
        self.cutscenes.chosen = Some((Row::Camera, i));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn cutscenes_page(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        _facts: &Facts,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        self.head(ui, head, doc, actions);
        if self.cutscenes.zoom < 1.0 {
            self.cutscenes.zoom = 1.0;
        }
        let Some(n) = self
            .cutscenes
            .name
            .as_ref()
            .and_then(|n| doc.scene.cutscenes.iter().position(|c| c.name == *n))
        else {
            self.fly_around(ui, body, doc);
            if doc.scene.cutscenes.is_empty() {
                self.first_cutscene(ui, body, doc, actions);
            }
            return;
        };
        let old = doc.scene.cutscenes[n].clone();
        let mut cut = old.clone();
        if self
            .cutscenes
            .chosen
            .is_some_and(|(row, i)| !row_is_there(&cut, row) || i >= items(&cut, row, doc).len())
        {
            self.cutscenes.chosen = None;
        }
        let stage = screen(body, false);
        self.film_room(ui, stage, doc, &mut cut);
        self.film_tools(ui, stage, doc, &mut cut);
        self.film_list(
            ui,
            Rect::from_min_max(body.min, pos2(stage.left() - 14.0, stage.bottom())),
            doc,
            &mut cut,
            actions,
        );
        let side = Rect::from_min_max(
            pos2(stage.right() + 14.0, body.top()),
            pos2(body.right(), stage.bottom()),
        );
        let gone = self.film_settings(ui, side, doc, &mut cut);
        let low = Rect::from_min_max(pos2(body.left(), stage.bottom() + 14.0), body.max);
        self.timeline(ui, low, doc, &mut cut);
        self.film_keys(ui, doc, &mut cut);
        if gone {
            let _ = doc.edit(|s, _| {
                s.cutscenes.remove(n);
                Ok(())
            });
            self.cutscenes = Page::default();
            return;
        }
        // The one that was open has been replaced in the meantime.
        if doc.scene.cutscenes.get(n).is_none_or(|c| *c != old) || cut == old {
            return;
        }
        doc.edit_cutscene(n, cut);
        if let Some(c) = doc.scene.cutscenes.get(n) {
            self.cutscenes.name = Some(c.name.clone());
        }
    }

    /// What is there before the first one.
    fn first_cutscene(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        let r = Rect::from_center_size(body.center(), vec2(470.0, 252.0));
        let p = w::float(ui, &c, r, 32.0);
        look::tile(
            &p,
            &c,
            Rect::from_min_size(r.min + vec2(26.0, 24.0), Vec2::splat(46.0)),
            icon::FILM,
            look::HOT,
        );
        look::text(
            &p,
            r.min + vec2(88.0, 47.0),
            Align2::LEFT_CENTER,
            "No cutscene in this scene yet",
            21.0,
            600.0,
            c.ink,
        );
        let words = "A camera that moves from view to view, people who walk, act and speak, and sounds, all along one timeline. It begins with what you see now: hold the right mouse button to fly to a good view first.";
        look::lines(
            &p,
            r.min + vec2(28.0, 88.0),
            Align2::LEFT_TOP,
            words,
            15.0,
            400.0,
            c.muted,
            r.width() - 56.0,
        );
        let (a, _) = look::pill(
            ui,
            &c,
            pos2(r.left() + 26.0, r.bottom() - 68.0),
            false,
            46.0,
            Kind::Hot,
            Some(icon::PLUS),
            "Make a cutscene",
        );
        if a.clicked() {
            self.new_cutscene(doc, actions);
        }
    }

    fn fly_around(&mut self, ui: &mut Ui, r: Rect, doc: &Doc) -> egui::Response {
        let a = ui.interact(r, ui.scope_id().with("room"), Sense::click_and_drag());
        if a.hovered() && ui.input(|i| i.pointer.secondary_pressed()) {
            self.leave_camera();
            (self.flying, self.glide) = (true, None);
        }
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        if a.hovered() && scroll != 0.0 {
            if self.flying {
                self.speed = (self.speed * (scroll * 0.004).exp()).clamp(0.5, 60.0);
            } else {
                self.leave_camera();
                let ray = Lens {
                    view: self.view(),
                    rect: r,
                }
                .ray(a.hover_pos().unwrap_or(r.center()));
                let far = (view::ground(doc, &ray) - ray.from)
                    .length()
                    .clamp(1.0, 60.0);
                self.eye += ray.dir * scroll * 0.0022 * far;
            }
        }
        a
    }

    /// The picture, with the ways of the camera and of everybody in it.
    fn film_room(&mut self, ui: &mut Ui, r: Rect, doc: &Doc, cut: &mut Cutscene) {
        let a = self.fly_around(ui, r, doc);
        let paint = ui.painter_at(r.shrink(1.0));
        let pointer = ui.input(|i| i.pointer.latest_pos());
        if let Some(f) = self.film()
            && !self.cutscenes.free
        {
            let mut over = f.run.overlay();
            // To work on it, one has to see it.
            if !self.cutscenes.playing {
                over.black = 0.0;
            }
            over.paint(&ui.painter_at(r), r, 30);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.cutscenes.hold = None;
        }
        if self.cutscenes.free {
            let lens = Lens {
                view: self.view(),
                rect: r,
            };
            let mut dots = vec![];
            self.draw_ways(&paint, &lens, doc, cut, &mut dots);
            let hot = self.film_handles(ui, &a, &paint, &lens, cut, pointer);
            if a.clicked_by(PointerButton::Primary)
                && !hot
                && let Some(p) = pointer
            {
                match dots.iter().find(|d| d.1.distance(p) < 13.0) {
                    Some(d) => self.choose(d.0, cut, doc),
                    None => self.choose_object(view::pick(doc, &lens.ray(p)), cut),
                }
            }
        } else if a.clicked_by(PointerButton::Primary)
            && let Some(p) = pointer
        {
            let lens = Lens {
                view: self.view(),
                rect: r,
            };
            self.choose_object(view::pick(doc, &lens.ray(p)), cut);
        }
        if let Some(id) = self
            .cutscenes
            .near
            .filter(|id| doc.scene.get(*id).is_some())
        {
            let words = format!("Give {} a part", name_of(doc, id));
            let (b, _) = look::pill(
                ui,
                &self.colours,
                pos2(r.right() - 16.0, r.bottom() - 58.0),
                true,
                42.0,
                Kind::Hot,
                Some(icon::PLUS),
                &words,
            );
            if b.clicked() {
                self.give_part(id, doc, cut);
            }
        }
    }

    fn choose_object(&mut self, id: Option<u32>, cut: &Cutscene) {
        let known = id.and_then(|id| cut.actors.iter().position(|a| a.object == id));
        self.cutscenes.near = id.filter(|_| known.is_none());
        self.cutscenes.chosen = known.filter(|a| !cut.actors[*a].path.is_empty()).map(|a| {
            let now = cut.actors[a]
                .path
                .iter()
                .rposition(|k| k.at <= self.cutscenes.time + 0.01)
                .unwrap_or(0);
            (Row::Path(a), now)
        });
    }

    fn give_part(&mut self, id: u32, doc: &Doc, cut: &mut Cutscene) {
        let Some(o) = doc.scene.get(id) else { return };
        cut.actors.push(Actor {
            object: id,
            path: vec![Stand {
                at: 0.0,
                position: o.position,
                rotation: Some(o.rotation),
                ..Default::default()
            }],
            ..Default::default()
        });
        self.cutscenes.near = None;
        self.cutscenes.chosen = Some((Row::Path(cut.actors.len() - 1), 0));
    }

    /// Choose something and go to its time.
    fn choose(&mut self, what: (Row, usize), cut: &Cutscene, doc: &Doc) {
        self.cutscenes.chosen = Some(what);
        self.cutscenes.near = None;
        if let Some(i) = items(cut, what.0, doc).get(what.1) {
            (self.cutscenes.seek, self.cutscenes.playing) = (Some(i.0), false);
        }
    }

    /// Lines of all ways, with a dot for every key.
    fn draw_ways(
        &self,
        paint: &Painter,
        lens: &Lens,
        doc: &Doc,
        cut: &Cutscene,
        dots: &mut Vec<((Row, usize), Pos2)>,
    ) {
        let mut way = |row: Row, keys: Vec<(f32, Way, Vec3)>, color: Color32| {
            let times: Vec<f32> = keys.iter().map(|k| k.0).collect();
            let ways: Vec<Way> = keys.iter().map(|k| k.1).collect();
            let places: Vec<Vec3> = keys.iter().map(|k| k.2).collect();
            for i in 1..keys.len() {
                if ways[i] == Way::Cut || places[i].distance(places[i - 1]) < 0.01 {
                    continue;
                }
                let at = |k: usize| {
                    path(
                        &times,
                        &ways,
                        &places,
                        times[i - 1] + (times[i] - times[i - 1]) * k as f32 / 24.0,
                    )
                    .unwrap_or(places[i])
                };
                for k in 0..24 {
                    // The last bit belongs to what comes after it.
                    let to = if k == 23 { places[i] } else { at(k + 1) };
                    if let Some(l) = lens.line(at(k), to) {
                        paint.line_segment(l, Stroke::new(4.0, Color32::from_black_alpha(90)));
                        paint.line_segment(l, Stroke::new(2.0, color));
                    }
                }
            }
            for (i, at) in places.iter().enumerate() {
                let Some(p) = lens.point(*at).filter(|p| lens.rect.contains(*p)) else {
                    continue;
                };
                let on = self.cutscenes.chosen == Some((row, i));
                paint.circle(
                    p,
                    if on { 9.0 } else { 7.0 },
                    if on {
                        look::ORANGE
                    } else {
                        Color32::from_black_alpha(190)
                    },
                    Stroke::new(2.0, if on { Color32::WHITE } else { color }),
                );
                look::text(
                    paint,
                    p,
                    Align2::CENTER_CENTER,
                    &(i + 1).to_string(),
                    9.5,
                    700.0,
                    Color32::WHITE,
                );
                dots.push(((row, i), p));
            }
        };
        for (i, a) in cut.actors.iter().enumerate() {
            // At the feet, where a path is easiest to read.
            let low = rig(doc, a.object)
                .and_then(|_| doc.scene.get(a.object))
                .map_or(0.0, |o| o.size[1] * 0.5 - 0.03);
            way(
                Row::Path(i),
                a.path
                    .iter()
                    .map(|k| (k.at, k.way, Vec3::from(k.position) - Vec3::Y * low))
                    .collect(),
                w::BLUE,
            );
        }
        way(
            Row::Camera,
            cut.camera
                .iter()
                .map(|k| (k.at, k.way, k.eye.into()))
                .collect(),
            look::HOT,
        );
        // The camera itself, with what it sees.
        let Some(v) = self.film().and_then(Preview::view) else {
            return;
        };
        let (tall, far) = ((v.fov * 0.5).tan(), 0.9);
        let wide = tall * lens.rect.aspect_ratio();
        let corner = |x: f32, y: f32| v.eye + v.rot * (Vec3::new(x * wide, y * tall, -1.0) * far);
        let all = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        for i in 0..4 {
            for (a, b) in [(v.eye, all[i]), (all[i], all[(i + 1) % 4])] {
                if let Some(l) = lens.line(a, b) {
                    paint.line_segment(l, Stroke::new(1.5, Color32::WHITE));
                }
            }
        }
    }

    /// Handles at the chosen key. Returns whether the mouse is on one.
    fn film_handles(
        &mut self,
        ui: &Ui,
        a: &egui::Response,
        paint: &Painter,
        lens: &Lens,
        cut: &mut Cutscene,
        pointer: Option<Pos2>,
    ) -> bool {
        let places: Vec<(Point, Vec3)> = match self.cutscenes.chosen {
            Some((Row::Camera, i)) => {
                let s = &cut.camera[i];
                let target = s.look.is_none().then_some((Point::Target, s.target.into()));
                if target.is_some()
                    && let Some(l) = lens.line(s.eye.into(), s.target.into())
                {
                    paint.add(Shape::dashed_line(
                        &l,
                        Stroke::new(1.5, look::HOT),
                        7.0,
                        5.0,
                    ));
                }
                [(Point::Eye, s.eye.into())]
                    .into_iter()
                    .chain(target)
                    .collect()
            }
            Some((Row::Path(k), i)) => vec![(Point::Place, cut.actors[k].path[i].position.into())],
            _ => return false,
        };
        let held = self.cutscenes.hold.as_ref().map(|h| (h.point, h.handle));
        let mut hot = held;
        let shown: Vec<_> = places
            .iter()
            .map(|(p, at)| {
                (
                    *p,
                    *at,
                    view::handles(lens, *at, Quat::IDENTITY, Tool::Move),
                )
            })
            .collect();
        if let (None, Some(m)) = (held, pointer.filter(|_| a.hovered() && !self.flying)) {
            hot = shown.iter().find_map(|(p, _, all)| {
                all.iter()
                    .rev()
                    .find(|h| h.is_near(m))
                    .map(|h| (*p, h.handle))
            });
        }
        for (p, _, all) in &shown {
            for h in all {
                h.draw(
                    paint,
                    hot == Some((*p, h.handle)),
                    held.is_some() && hot != Some((*p, h.handle)),
                );
            }
        }
        let (Some(m), Some((point, handle))) = (pointer, hot) else {
            return hot.is_some();
        };
        let Some(at) = places.iter().find(|p| p.0 == point).map(|p| p.1) else {
            return true;
        };
        if held.is_none()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(grab) = view::slide(handle, at, Quat::IDENTITY, &lens.ray(m))
        {
            self.cutscenes.hold = Some(Hold {
                point,
                handle,
                start: at,
                grab,
            });
        }
        if let Some(h) = &self.cutscenes.hold
            && let Some(now) = view::slide(h.handle, h.start, Quat::IDENTITY, &lens.ray(m))
        {
            let mut to = h.start + now - h.grab;
            if ui.input(|i| i.modifiers.command) {
                to = h.start + ((now - h.grab) * 4.0).round() / 4.0;
            }
            let to = round(to.clamp(Vec3::splat(-9000.0), Vec3::splat(9000.0)));
            match (self.cutscenes.chosen, h.point) {
                (Some((Row::Camera, i)), Point::Eye) => cut.camera[i].eye = to,
                (Some((Row::Camera, i)), Point::Target) => cut.camera[i].target = to,
                (Some((Row::Path(k), i)), _) => cut.actors[k].path[i].position = to,
                _ => {}
            }
        }
        ui.ctx().set_cursor_icon(if self.cutscenes.hold.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
        true
    }

    /// The buttons over the picture.
    fn film_tools(&mut self, ui: &mut Ui, r: Rect, doc: &Doc, cut: &mut Cutscene) {
        let c = self.colours;
        let y = r.top() + 14.0;
        let (words, path) = if self.cutscenes.free {
            ("Look through the camera", icon::FILM)
        } else {
            ("Look around freely", icon::EYE)
        };
        let (a, q) = look::pill(
            ui,
            &Palette { fill: c.panel, ..c },
            pos2(r.left() + 14.0, y),
            false,
            40.0,
            Kind::Plain,
            Some(path),
            words,
        );
        if a.on_hover_text("V").clicked() {
            self.switch_camera();
        }
        let (a, _) = look::pill(
            ui,
            &c,
            pos2(q.right() + 8.0, y),
            false,
            40.0,
            Kind::Main,
            Some(icon::PLUS),
            "Keep this view",
        );
        if a.on_hover_text("Make this view the camera's at the time of the line, or change the key that is there (C)").clicked() {
            self.keep_view(doc, cut);
        }
        if self.cutscenes.free && !self.flying {
            let words = "Hold the right mouse button and use WASD to fly";
            look::text(
                &ui.painter_at(r),
                pos2(r.center().x, r.bottom() - 20.0),
                Align2::CENTER_CENTER,
                words,
                13.0,
                500.0,
                Color32::from_white_alpha(190),
            );
        }
    }

    fn switch_camera(&mut self) {
        if self.cutscenes.free {
            self.cutscenes.free = false;
        } else {
            self.leave_camera();
            // A little back, or the camera would sit in the middle of the picture.
            self.eye += self.free_view().rot * Vec3::new(0.0, 0.5, 2.5);
        }
    }

    /// All cutscenes of the scene, and who takes part in the open one.
    fn film_list(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        doc: &mut Doc,
        cut: &mut Cutscene,
        actions: &mut Vec<Action>,
    ) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        look::text(
            &p,
            r.min + vec2(18.0, 27.0),
            Align2::LEFT_CENTER,
            "Cutscenes",
            17.0,
            600.0,
            c.ink,
        );
        if w::tool(
            ui,
            &c,
            pos2(r.right() - 28.0, r.top() + 27.0),
            "Another cutscene",
            "",
            icon::PLUS,
            false,
        ) {
            self.new_cutscene(doc, actions);
        }
        let list = Rect::from_min_max(r.min + vec2(10.0, 52.0), r.max - vec2(10.0, 10.0));
        let (mut open, mut out) = (None, None);
        w::column(ui, "cutscenes", list, |ui| {
            for other in &doc.scene.cutscenes {
                let on = Some(&other.name) == self.cutscenes.name.as_ref();
                if w::row(
                    ui,
                    &c,
                    &other.name,
                    Some(if other.start { icon::PLAY } else { icon::FILM }),
                    &format!("{} s", plain(other.seconds, 1)),
                    if other.start {
                        "Plays when the scene starts"
                    } else {
                        "Plays when a script says cutscene(\"name\")"
                    },
                    on,
                ) && !on
                {
                    open = Some(other.name.clone());
                }
            }
            w::gap_line(ui, &c);
            w::label(ui, &c, "Who takes part");
            for (i, a) in cut.actors.iter().enumerate() {
                let on = matches!(self.cutscenes.chosen, Some((Row::Path(k) | Row::Acts(k) | Row::Faces(k), _)) if k == i);
                let (q, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                let hit = look::tap(
                    ui,
                    &format!("Actor {i}"),
                    Rect::from_min_max(q.min, q.max - vec2(34.0, 0.0)),
                );
                let p = ui.painter();
                p.rect_filled(
                    q,
                    look::round(9.0),
                    if on {
                        look::ORANGE.gamma_multiply(0.18)
                    } else {
                        c.fill.gamma_multiply(look::lit(ui, &hit))
                    },
                );
                look::icon(
                    p,
                    if rig(doc, a.object).is_some() {
                        icon::PEOPLE
                    } else {
                        icon::CUBE
                    },
                    pos2(q.left() + 18.0, q.center().y),
                    16.0,
                    1.8,
                    c.ink,
                );
                look::short(
                    p,
                    pos2(q.left() + 34.0, q.center().y),
                    &name_of(doc, a.object),
                    14.0,
                    500.0,
                    c.ink,
                    q.width() - 70.0,
                );
                if hit.clicked() && !a.path.is_empty() {
                    self.cutscenes.chosen = Some((Row::Path(i), 0));
                }
                if w::tool(
                    ui,
                    &c,
                    pos2(q.right() - 16.0, q.center().y),
                    &format!("Take out {i}"),
                    "",
                    icon::CLOSE,
                    false,
                ) {
                    out = Some(i);
                }
            }
            let free: Vec<&Object> = doc
                .scene
                .objects
                .iter()
                .filter(|o| !o.locked && !cut.actors.iter().any(|a| a.object == o.id))
                .collect();
            let all: Vec<(String, String)> = free
                .iter()
                .map(|o| (o.name.clone(), String::new()))
                .collect();
            if let Some(i) = w::list(ui, &c, "", "", "Add somebody or something", &all) {
                self.give_part(free[i].id, doc, cut);
            }
            let wrong = cut.troubles(&doc.scene, &doc.library);
            if !wrong.is_empty() {
                w::gap_line(ui, &c);
                for t in wrong.iter().take(4) {
                    w::about(ui, &c, t);
                }
            }
        });
        if let Some(i) = out {
            cut.actors.remove(i);
            self.cutscenes.chosen = None;
        }
        if let Some(name) = open {
            self.open_cutscene(&name);
        }
    }

    /// The settings at the right. Returns whether the whole cutscene is to be deleted.
    fn film_settings(&mut self, ui: &mut Ui, r: Rect, doc: &Doc, cut: &mut Cutscene) -> bool {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        let chosen = self.cutscenes.chosen;
        let title = match chosen {
            None => "This cutscene".to_string(),
            Some((Row::Camera, i)) => format!("Camera {}", i + 1),
            Some((Row::Path(a), i)) => {
                format!("{}, place {}", name_of(doc, cut.actors[a].object), i + 1)
            }
            Some((Row::Acts(_), _)) => "Animation".into(),
            Some((Row::Faces(_), _)) => "Face".into(),
            Some((Row::Words, _)) => "Words".into(),
            Some((Row::Sounds, _)) => "Sound".into(),
            Some((Row::Events, _)) => "Message to scripts".into(),
        };
        look::short(
            &p,
            r.min + vec2(18.0, 27.0),
            &title,
            17.0,
            600.0,
            c.ink,
            r.width() - 70.0,
        );
        if chosen.is_some()
            && w::tool(
                ui,
                &c,
                pos2(r.right() - 28.0, r.top() + 27.0),
                "Back to the cutscene",
                "Esc",
                icon::CLOSE,
                false,
            )
        {
            self.cutscenes.chosen = None;
            return false;
        }
        let list = Rect::from_min_max(r.min + vec2(12.0, 52.0), r.max - vec2(12.0, 10.0));
        let (mut gone, mut remove) = (false, false);
        let long = cut.seconds;
        let id = ui.scope_id().with(("settings", format!("{chosen:?}")));
        ui.push_id(id, |ui| {
            w::column(ui, "settings", list, |ui| match chosen {
                None => gone = whole(ui, &c, doc, cut),
                Some((row, i)) => {
                    let before = with_row!(cut, row, l => l[i].at);
                    let mut at = before;
                    w::amount(
                        ui,
                        &c,
                        "Time",
                        "Seconds from the start",
                        &mut at,
                        0.02,
                        (0.0, long),
                        " s",
                    );
                    with_row!(cut, row, l => l[i].at = at);
                    match row {
                        Row::Camera => shot(ui, &c, doc, &mut cut.camera, i),
                        Row::Path(a) => stand(ui, &c, doc, &mut cut.actors[a], i),
                        Row::Acts(a) => act(ui, &c, doc, &mut cut.actors[a], i),
                        Row::Faces(a) => {
                            let id = cut.actors[a].object;
                            let all: Vec<(String, String)> =
                                [("As usual".to_string(), "Blinks by itself".to_string())]
                                    .into_iter()
                                    .chain(
                                        faces(doc, id)
                                            .into_iter()
                                            .map(|f| (w::spoken(&f), String::new())),
                                    )
                                    .collect();
                            let f: &mut Mood = &mut cut.actors[a].faces[i];
                            let now = if f.name.is_empty() {
                                all[0].0.clone()
                            } else {
                                w::spoken(&f.name)
                            };
                            if let Some(k) = w::list(ui, &c, "Face", "", &now, &all) {
                                f.name = if k == 0 {
                                    String::new()
                                } else {
                                    faces(doc, id)[k - 1].clone()
                                };
                            }
                        }
                        Row::Words => words(ui, &c, &mut cut.words[i], long),
                        Row::Sounds => noise(ui, &c, doc, &mut cut.sounds[i]),
                        Row::Events => event(ui, &c, &mut cut.events[i]),
                    }
                    if at != before {
                        let new = with_row!(cut, row, l => settle(l, i));
                        self.cutscenes.chosen = Some((row, new));
                        self.cutscenes.seek = Some(at);
                    }
                    ui.add_space(8.0);
                    remove = w::wide(ui, &c, "Delete", Some(icon::TRASH), Kind::Plain);
                }
            })
        });
        if remove {
            self.remove_chosen(cut);
        }
        gone
    }

    fn remove_chosen(&mut self, cut: &mut Cutscene) {
        if let Some((row, i)) = self.cutscenes.chosen.take() {
            with_row!(cut, row, l => if i < l.len() { l.remove(i); });
        }
    }

    /// Another thing in a row, at the time of the line.
    fn add_to(&mut self, row: Row, at: f32, doc: &Doc, cut: &mut Cutscene) {
        if row == Row::Camera {
            self.keep_view(doc, cut);
            return;
        }
        let n = match row {
            Row::Path(a) => {
                let id = cut.actors[a].object;
                let place = self
                    .film()
                    .and_then(|f| f.world.object(id))
                    .or_else(|| doc.scene.get(id))
                    .map_or([0.0; 3], |o| round(o.pos()));
                // On the path itself where there is one, and not on what lifts them.
                let (times, ways): (Vec<f32>, Vec<Way>) =
                    cut.actors[a].path.iter().map(|k| (k.at, k.way)).unzip();
                let places: Vec<Vec3> = cut.actors[a]
                    .path
                    .iter()
                    .map(|k| k.position.into())
                    .collect();
                let position = path(&times, &ways, &places, at)
                    .filter(|_| times[0] <= at)
                    .map_or(place, round);
                cut.actors[a].path.push(Stand {
                    at,
                    position,
                    ..Default::default()
                });
                cut.actors[a].path.len()
            }
            Row::Acts(a) => {
                let usual = rig(doc, cut.actors[a].object)
                    .map(|r| r.names().into_iter().map(String::from).collect::<Vec<_>>())
                    .unwrap_or_default();
                let name = usual
                    .iter()
                    .find(|n| n.eq_ignore_ascii_case("wave"))
                    .or(usual.first())
                    .cloned()
                    .unwrap_or_default();
                cut.actors[a].animations.push(Act {
                    at,
                    name,
                    ..Default::default()
                });
                cut.actors[a].animations.len()
            }
            Row::Faces(a) => {
                let all = faces(doc, cut.actors[a].object);
                let name = all
                    .iter()
                    .find(|f| *f == "smile")
                    .or(all.last())
                    .cloned()
                    .unwrap_or_default();
                cut.actors[a].faces.push(Mood { at, name });
                cut.actors[a].faces.len()
            }
            Row::Words => {
                cut.words.push(Words {
                    at,
                    text: "Something to say".into(),
                    ..Default::default()
                });
                cut.words.len()
            }
            Row::Sounds => {
                cut.sounds.push(Noise {
                    at,
                    ..Default::default()
                });
                cut.sounds.len()
            }
            Row::Events => {
                cut.events.push(Event {
                    at,
                    send: "hello".into(),
                    value: serde_json::Value::Null,
                });
                cut.events.len()
            }
            Row::Camera => return,
        };
        let i = with_row!(cut, row, l => settle(l, n - 1));
        self.cutscenes.chosen = Some((row, i));
    }

    fn film_keys(&mut self, ui: &Ui, doc: &Doc, cut: &mut Cutscene) {
        if ui.ctx().egui_wants_keyboard_input() || self.flying || self.waiting.is_some() {
            return;
        }
        let hit = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::NONE, Key::Space) {
            self.play_film(cut);
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.remove_chosen(cut);
        }
        if hit(Modifiers::NONE, Key::Escape) {
            (self.cutscenes.chosen, self.cutscenes.near) = (None, None);
        }
        if hit(Modifiers::NONE, Key::V) {
            self.switch_camera();
        }
        if hit(Modifiers::NONE, Key::C) {
            self.keep_view(doc, cut);
        }
        if hit(Modifiers::NONE, Key::Home) {
            self.cutscenes.seek = Some(0.0);
        }
        for (key, by) in [(Key::ArrowLeft, -0.1), (Key::ArrowRight, 0.1)] {
            if hit(Modifiers::NONE, key) {
                (self.cutscenes.seek, self.cutscenes.playing) = (
                    Some((self.cutscenes.time + by).clamp(0.0, cut.seconds)),
                    false,
                );
            }
        }
    }

    fn play_film(&mut self, cut: &Cutscene) {
        let p = &mut self.cutscenes;
        p.playing = !p.playing;
        if p.playing && p.time >= cut.seconds - 0.03 {
            p.seek = Some(0.0);
        }
    }

    /// Everything along the time.
    fn timeline(&mut self, ui: &mut Ui, r: Rect, doc: &Doc, cut: &mut Cutscene) {
        let c = self.colours;
        let p = w::float(ui, &c, r, 24.0);
        // Play, and what the time is.
        let y = r.top() + 27.0;
        let (a, q) = look::pill(
            ui,
            &c,
            pos2(r.left() + 12.0, y - 18.0),
            false,
            36.0,
            Kind::Hot,
            Some(if self.cutscenes.playing {
                icon::PAUSE
            } else {
                icon::PLAY
            }),
            if self.cutscenes.playing {
                "Pause"
            } else {
                "Play it"
            },
        );
        if a.on_hover_text("Space").clicked() {
            self.play_film(cut);
        }
        if w::tool(
            ui,
            &c,
            pos2(q.right() + 26.0, y),
            "To the start",
            "Home",
            icon::AGAIN,
            false,
        ) {
            self.cutscenes.seek = Some(0.0);
        }
        if w::tool(
            ui,
            &c,
            pos2(q.right() + 66.0, y),
            "Again and again",
            "",
            icon::LOOP,
            self.cutscenes.again,
        ) {
            self.cutscenes.again = !self.cutscenes.again;
        }
        look::text(
            &p,
            pos2(q.right() + 96.0, y),
            Align2::LEFT_CENTER,
            &format!(
                "{:.2} s  of {} s",
                self.cutscenes.time,
                plain(cut.seconds, 2)
            ),
            14.0,
            550.0,
            c.ink,
        );
        look::text(
            &p,
            pos2(r.right() - 20.0, y),
            Align2::RIGHT_CENTER,
            "Double-click a row to add something.  Ctrl and the wheel: closer or wider",
            12.5,
            450.0,
            c.muted,
        );

        let time = Rect::from_min_max(
            pos2(r.left() + SIDE + 12.0, r.top() + 50.0),
            r.max - vec2(20.0, 12.0),
        );
        let ruler = Rect::from_min_max(time.min, pos2(time.right(), time.top() + 22.0));
        let field = Rect::from_min_max(pos2(time.left(), ruler.bottom() + 4.0), time.max);
        let all = rows(cut, doc);
        let (over, scroll, zoom, side) = (
            ui.rect_contains_pointer(r),
            ui.input(|i| i.smooth_scroll_delta()),
            ui.input(|i| i.zoom_delta()),
            ui.input(|i| i.pointer.latest_pos()),
        );
        let least = time.width() / (cut.seconds * 1.04);
        let s = &mut self.cutscenes;
        if over {
            if zoom != 1.0
                && let Some(m) = side
            {
                let at = s.from + (m.x - time.left()) / (least * s.zoom);
                s.zoom = (s.zoom * zoom).clamp(1.0, 30.0);
                s.from = at - (m.x - time.left()) / (least * s.zoom);
            } else {
                s.from -= scroll.x / (least * s.zoom);
                s.down -= scroll.y;
            }
        }
        let wide = least * s.zoom;
        s.from = s
            .from
            .clamp(0.0, (cut.seconds * 1.04 - time.width() / wide).max(0.0));
        s.down = s
            .down
            .clamp(0.0, (all.len() as f32 * HIGH - field.height()).max(0.0));
        let (from, down) = (s.from, s.down);
        let x_of = |t: f32| time.left() + (t - from) * wide;
        let t_of = |x: f32| from + (x - time.left()) / wide;

        // The ruler.
        let step = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0]
            .into_iter()
            .find(|s| s * wide >= 58.0)
            .unwrap_or(600.0);
        let b = ui.interact(
            ruler.expand2(vec2(6.0, 2.0)),
            ui.scope_id().with("ruler"),
            Sense::click_and_drag(),
        );
        let rp = ui.painter_at(ruler.expand2(vec2(8.0, 0.0)));
        for k in (t_of(time.left()) / step).floor().max(0.0) as i32.. {
            let t = k as f32 * step;
            if x_of(t) > time.right() || t > cut.seconds + 1e-3 {
                break;
            }
            look::text(
                &rp,
                pos2(x_of(t), ruler.center().y - 2.0),
                Align2::CENTER_CENTER,
                &plain(t, 2),
                12.0,
                450.0,
                c.muted,
            );
        }
        if b.is_pointer_button_down_on()
            && let Some(m) = b.interact_pointer_pos()
        {
            (self.cutscenes.seek, self.cutscenes.playing) =
                (Some(t_of(m.x).clamp(0.0, cut.seconds)), false);
        }

        // The rows, and what is in them.
        let b = ui.interact(field, ui.scope_id().with("field"), Sense::click_and_drag());
        let fp = ui.painter_at(field.expand2(vec2(8.0, 0.0)));
        let sides = ui.painter_at(Rect::from_min_max(
            pos2(r.left(), field.top()),
            pos2(field.left() - 8.0, field.bottom()),
        ));
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut under: Option<(Row, usize, bool)> = None;
        let mut add = None;
        for (n, (row, name, path)) in all.iter().enumerate() {
            let q = Rect::from_min_size(
                pos2(field.left(), field.top() + n as f32 * HIGH - down),
                vec2(field.width(), HIGH),
            );
            if q.bottom() < field.top() || q.top() > field.bottom() {
                continue;
            }
            let inner = matches!(row, Row::Acts(_) | Row::Faces(_));
            let on = self.cutscenes.chosen.is_some_and(|ch| ch.0 == *row);
            fp.rect_filled(
                Rect::from_min_max(
                    pos2(x_of(0.0), q.top() + 2.0),
                    pos2(x_of(cut.seconds), q.bottom() - 2.0),
                ),
                look::round(9.0),
                if on {
                    look::hover(&c, c.fill, 1.0)
                } else {
                    c.fill
                },
            );
            let x = r.left() + if inner { 40.0 } else { 24.0 };
            look::icon(
                &sides,
                path,
                pos2(x, q.center().y),
                15.0,
                1.8,
                if on { look::ORANGE } else { c.muted },
            );
            look::short(
                &sides,
                pos2(x + 15.0, q.center().y),
                name,
                13.5,
                if inner { 450.0 } else { 550.0 },
                if inner { c.muted } else { c.ink },
                field.left() - x - 50.0,
            );
            let button = pos2(field.left() - 22.0, q.center().y);
            if field.y_range().contains(button.y)
                && w::tool(
                    ui,
                    &c,
                    button,
                    &format!("Add to {name} {n}"),
                    "",
                    icon::PLUS,
                    false,
                )
            {
                add = Some((*row, self.cutscenes.time));
            }
            let things = items(cut, *row, doc);
            // Between two keys something moves, unless the second is a cut.
            let ways: Vec<Way> = match row {
                Row::Camera => cut.camera.iter().map(|k| k.way).collect(),
                Row::Path(a) => cut.actors[*a].path.iter().map(|k| k.way).collect(),
                _ => vec![],
            };
            for i in 1..ways.len() {
                let (a, b) = (x_of(things[i - 1].0), x_of(things[i].0));
                match ways[i] {
                    Way::Cut => fp.line_segment(
                        [pos2(b, q.top() + 3.0), pos2(b, q.bottom() - 3.0)],
                        Stroke::new(2.0, c.ink),
                    ),
                    way => fp.hline(
                        a..=b,
                        q.center().y,
                        Stroke::new(if way == Way::Smooth { 4.0 } else { 2.0 }, c.dots),
                    ),
                };
            }
            for (i, (at, long, words)) in things.iter().enumerate() {
                let on = self.cutscenes.chosen == Some((*row, i));
                let color = match row {
                    Row::Camera => look::HOT,
                    Row::Path(_) => w::BLUE,
                    Row::Acts(_) => w::LEAF,
                    Row::Faces(_) => Color32::from_rgb(0xe0, 0x9a, 0x1f),
                    Row::Words => Color32::from_rgb(0x8d, 0x6b, 0xf0),
                    Row::Sounds => Color32::from_rgb(0x1f, 0xa7, 0xa0),
                    Row::Events => Color32::from_rgb(0xd0, 0x5c, 0x9c),
                };
                let x = x_of(*at);
                let hit = if matches!(row, Row::Camera | Row::Path(_)) {
                    let d = if on { 8.5 } else { 7.0 };
                    let at = pos2(x, q.center().y);
                    fp.add(Shape::convex_polygon(
                        vec![
                            at - vec2(0.0, d),
                            at + vec2(d, 0.0),
                            at + vec2(0.0, d),
                            at - vec2(d, 0.0),
                        ],
                        if on { look::ORANGE } else { color },
                        Stroke::new(if on { 2.5 } else { 1.5 }, if on { c.ink } else { c.panel }),
                    ));
                    Rect::from_center_size(at, vec2(20.0, HIGH))
                } else {
                    let g = look::galley(&fp, words, 12.5, 550.0, Color32::WHITE, f32::INFINITY);
                    let size = if *long > 0.0 {
                        (long * wide).max(8.0)
                    } else {
                        g.size().x.min(130.0) + 18.0
                    };
                    let bar = Rect::from_min_max(
                        pos2(x, q.top() + 4.0),
                        pos2(x + size, q.bottom() - 4.0),
                    );
                    fp.rect_filled(bar, look::round(7.0), color);
                    if on {
                        fp.rect_stroke(
                            bar,
                            look::round(7.0),
                            Stroke::new(2.5, c.ink),
                            StrokeKind::Inside,
                        );
                    }
                    fp.with_clip_rect(bar.shrink2(vec2(5.0, 0.0)).intersect(fp.clip_rect()))
                        .galley(
                            pos2(bar.left() + 8.0, bar.center().y - g.size().y * 0.5),
                            g,
                            Color32::WHITE,
                        );
                    bar
                };
                if let Some(m) = pointer.filter(|m| b.hovered() && hit.contains(*m)) {
                    let ends = match row {
                        Row::Words => true,
                        Row::Acts(a) => cut.actors[*a].animations[i].seconds > 0.0,
                        _ => false,
                    };
                    under = Some((*row, i, ends && m.x > hit.right() - 7.0));
                }
            }
        }
        // The line of now, over all of it.
        let x = x_of(self.cutscenes.time);
        if (time.left() - 1.0..=time.right() + 1.0).contains(&x) {
            p.vline(
                x,
                ruler.center().y + 4.0..=field.bottom(),
                Stroke::new(2.0, look::ORANGE),
            );
            p.add(Shape::convex_polygon(
                vec![
                    pos2(x - 7.0, ruler.top() + 8.0),
                    pos2(x + 7.0, ruler.top() + 8.0),
                    pos2(x, ruler.bottom() + 2.0),
                ],
                look::ORANGE,
                Stroke::NONE,
            ));
        }
        let row_at = |m: Pos2| {
            all.get(((m.y - field.top() + down) / HIGH).max(0.0) as usize)
                .map(|r| r.0)
        };
        if let Some((_, _, end)) = under {
            ui.ctx().set_cursor_icon(if end {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::PointingHand
            });
        }
        if b.hovered()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(m) = pointer
        {
            match under {
                Some((row, i, end)) => {
                    self.cutscenes.chosen = Some((row, i));
                    self.cutscenes.near = None;
                    self.cutscenes.pull = Some(if end {
                        Pull::End
                    } else {
                        Pull::Move(t_of(m.x) - items(cut, row, doc)[i].0)
                    });
                }
                None => self.cutscenes.pull = Some(Pull::Time),
            }
        }
        if b.clicked()
            && under.is_some()
            && let Some((row, i)) = self.cutscenes.chosen
        {
            self.choose((row, i), cut, doc);
        }
        if let (true, Some(pull), Some(m)) =
            (b.is_pointer_button_down_on(), self.cutscenes.pull, pointer)
        {
            let free = ui.input(|i| i.modifiers.command);
            let snap = |t: f32| {
                if free {
                    (t * 1000.0).round() / 1000.0
                } else {
                    (t * 20.0).round() / 20.0
                }
            };
            match (pull, self.cutscenes.chosen) {
                (Pull::Time, _) => {
                    (self.cutscenes.seek, self.cutscenes.playing) =
                        (Some(t_of(m.x).clamp(0.0, cut.seconds)), false)
                }
                // Only once the mouse has really moved, so that a click changes nothing.
                (Pull::Move(taken), Some((row, i))) if b.dragged() => {
                    let to = snap(t_of(m.x) - taken).clamp(0.0, cut.seconds);
                    let i = with_row!(cut, row, l => { l[i].at = to; settle(l, i) });
                    self.cutscenes.chosen = Some((row, i));
                    if matches!(row, Row::Camera | Row::Path(_)) {
                        self.cutscenes.seek = Some(to);
                    }
                }
                (Pull::End, Some((Row::Words, i))) if b.dragged() => {
                    cut.words[i].seconds = (snap(t_of(m.x)) - cut.words[i].at).clamp(0.2, 3600.0)
                }
                (Pull::End, Some((Row::Acts(a), i))) if b.dragged() => {
                    let x = &mut cut.actors[a].animations[i];
                    x.seconds = (snap(t_of(m.x)) - x.at).clamp(0.2, 3600.0);
                }
                _ => {}
            }
        } else if !ui.input(|i| i.pointer.primary_down()) {
            self.cutscenes.pull = None;
        }
        if b.double_clicked()
            && under.is_none()
            && let Some(m) = pointer
        {
            add = row_at(m).map(|row| (row, snap_to(t_of(m.x)).clamp(0.0, cut.seconds)));
        }
        if let Some((row, at)) = add {
            self.cutscenes.time = at;
            self.cutscenes.seek = Some(at);
            self.add_to(row, at, doc, cut);
        }
    }
}

#[cfg(test)]
impl Page {
    /// Choose the next thing of any row, for tests that press everything.
    pub fn choose_any(&mut self, doc: &Doc, n: usize) {
        let Some(cut) = self
            .name
            .as_ref()
            .and_then(|n| doc.scene.cutscenes.iter().find(|c| c.name == *n))
        else {
            return;
        };
        let all: Vec<(Row, usize)> = rows(cut, doc)
            .into_iter()
            .flat_map(|r| (0..items(cut, r.0, doc).len()).map(move |i| (r.0, i)))
            .collect();
        self.chosen = all.get(n % (all.len() + 1)).copied();
        self.free = n % 2 == 1;
    }
    pub fn now(&self) -> (f32, bool, Option<usize>) {
        (self.time, self.playing, self.chosen.map(|c| c.1))
    }
}

fn snap_to(t: f32) -> f32 {
    (t * 20.0).round() / 20.0
}

/// A line of text with its name over it.
fn line(ui: &mut Ui, c: &Palette, name: &str, hint: &str, t: &mut String) {
    w::label(ui, c, name);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    // Two fields below each other must not be taken for one.
    ui.push_id(name, |ui| w::field(ui, c, r, t, hint, None));
}

fn whole(ui: &mut Ui, c: &Palette, doc: &Doc, cut: &mut Cutscene) -> bool {
    line(ui, c, "Name", "Scripts play it by this name", &mut cut.name);
    w::amount(
        ui,
        c,
        "Length",
        "Seconds",
        &mut cut.seconds,
        0.05,
        (0.1, 3600.0),
        " s",
    );
    w::switch(
        ui,
        c,
        "Plays when the scene starts",
        "Otherwise a script plays it with cutscene(\"its name\")",
        &mut cut.start,
    );
    w::switch(
        ui,
        c,
        "Dark bars",
        "Above and below, as in the cinema",
        &mut cut.bars,
    );
    w::switch(ui, c, "Space skips it", "", &mut cut.skip);
    w::slider(
        ui,
        c,
        "From black",
        "Seconds at the start",
        &mut cut.fade_in,
        (0.0, 5.0),
        " s",
        Some(0.0),
    );
    w::slider(
        ui,
        c,
        "To black",
        "Seconds at the end",
        &mut cut.fade_out,
        (0.0, 5.0),
        " s",
        Some(0.0),
    );
    w::switch(
        ui,
        c,
        "The player can be seen",
        "The player's own figure, where it stands in the scene",
        &mut cut.show_player,
    );
    w::switch(
        ui,
        c,
        "All go back afterwards",
        "Everybody and everything returns to where it was",
        &mut cut.put_back,
    );
    let sounds: Vec<(String, String)> = [("None".to_string(), String::new())]
        .into_iter()
        .chain(
            crate::studio::names(&doc.sounds())
                .into_iter()
                .map(|n| (n, String::new())),
        )
        .collect();
    if let Some(i) = w::list(
        ui,
        c,
        "Music",
        "A piece from the Music page, in place of the scene's own",
        cut.music.as_deref().unwrap_or("None"),
        &sounds,
    ) {
        cut.music = (i > 0).then(|| sounds[i].0.clone());
    }
    ui.add_space(8.0);
    w::wide(
        ui,
        c,
        "Delete this cutscene",
        Some(icon::TRASH),
        Kind::Plain,
    )
}

fn shot(ui: &mut Ui, c: &Palette, doc: &Doc, all: &mut [Shot], i: usize) {
    let s = &mut all[i];
    if i > 0 {
        w::choice(ui, c, "How it gets here", &mut s.way, &Way::ALL);
    }
    let lens = match s.fov {
        v if v < 24.0 => "close-up",
        v if v < 40.0 => "as the eye sees",
        v if v < 62.0 => "usual",
        _ => "wide",
    };
    w::slider(
        ui,
        c,
        &format!("Lens, {lens}"),
        "How much is in the picture, in degrees from top to bottom",
        &mut s.fov,
        (8.0, 100.0),
        "°",
        Some(45.0),
    );
    let things: Vec<&Object> = doc.scene.objects.iter().filter(|o| !o.locked).collect();
    let names: Vec<(String, String)> =
        [("A point".to_string(), "It stays where it is".to_string())]
            .into_iter()
            .chain(things.iter().map(|o| (o.name.clone(), String::new())))
            .collect();
    if let Some(k) = w::list(
        ui,
        c,
        "Looks at",
        "It follows somebody wherever they go",
        &s.look.map_or("A point".into(), |id| name_of(doc, id)),
        &names,
    ) {
        s.look = (k > 0).then(|| things[k - 1].id);
    }
    w::slider(
        ui,
        c,
        "Held in the hand",
        "How much the camera moves by itself",
        &mut s.shake,
        (0.0, 1.5),
        "",
        Some(0.0),
    );
    w::slider(
        ui,
        c,
        "Tilt",
        "",
        &mut s.roll,
        (-45.0, 45.0),
        "°",
        Some(0.0),
    );
    w::triple(ui, c, "Stands at", &mut s.eye, 0.02, -9999.0);
    if s.look.is_none() {
        w::triple(ui, c, "The point", &mut s.target, 0.02, -9999.0);
    }
}

fn stand(ui: &mut Ui, c: &Palette, doc: &Doc, a: &mut Actor, i: usize) {
    let walks = rig(doc, a.object).is_some();
    w::switch(
        ui,
        c,
        "Only there in this cutscene",
        "Hidden in the rest of the game",
        &mut a.only_here,
    );
    if i > 0 {
        let (from, to) = (a.path[i - 1].clone(), &a.path[i]);
        let far = (Vec3::from(to.position) - Vec3::from(from.position))
            .with_y(0.0)
            .length();
        let speed = far / (to.at - from.at).max(0.01);
        if walks && far > 0.05 && to.way != Way::Cut {
            let how = match speed {
                v if v < 0.6 => "very slow",
                v if v < 2.2 => "a walk",
                v if v < 6.5 => "a run",
                _ => "faster than anybody runs",
            };
            w::about(
                ui,
                c,
                &format!(
                    "{} m in {} s: {how}",
                    plain(far, 1),
                    plain(to.at - from.at, 2)
                ),
            );
        }
        w::choice(ui, c, "How they get here", &mut a.path[i].way, &Way::ALL);
    }
    let k = &mut a.path[i];
    w::triple(ui, c, "Place", &mut k.position, 0.02, -9999.0);
    let mut turned = k.rotation.is_some();
    if w::switch(
        ui,
        c,
        if walks {
            "Turns when there"
        } else {
            "Turned here"
        },
        if walks {
            "Otherwise they go on looking where they went"
        } else {
            "Otherwise it stays as it was"
        },
        &mut turned,
    ) {
        k.rotation = turned.then(|| doc.scene.get(a.object).map_or([0.0; 3], |o| o.rotation));
    }
    match &mut k.rotation {
        Some(r) if walks => {
            let mut yaw = (r[1] + 180.0).rem_euclid(360.0) - 180.0;
            if w::slider(
                ui,
                c,
                "Direction",
                "0 looks towards +Z",
                &mut yaw,
                (-180.0, 180.0),
                "°",
                None,
            ) {
                *r = [0.0, yaw, 0.0];
            }
        }
        Some(r) => {
            w::triple(ui, c, "Degrees", r, 0.5, -9999.0);
        }
        None => {}
    }
}

fn act(ui: &mut Ui, c: &Palette, doc: &Doc, a: &mut Actor, i: usize) {
    let names: Vec<String> = rig(doc, a.object)
        .map(|r| r.names().into_iter().map(String::from).collect())
        .unwrap_or_default();
    let x = &mut a.animations[i];
    let all: Vec<(String, String)> = [(
        "As usual".to_string(),
        "Stands, walks and runs by themselves".to_string(),
    )]
    .into_iter()
    .chain(names.iter().map(|n| (n.clone(), String::new())))
    .collect();
    if let Some(k) = w::list(
        ui,
        c,
        "Animation",
        "",
        if x.name.is_empty() {
            "As usual"
        } else {
            &x.name
        },
        &all,
    ) {
        x.name = if k == 0 {
            String::new()
        } else {
            names[k - 1].clone()
        };
    }
    let mut again = x.seconds > 0.0;
    if w::switch(
        ui,
        c,
        "Again and again",
        "Otherwise it plays once, to its end",
        &mut again,
    ) {
        x.seconds = if again { 2.0 } else { 0.0 };
    }
    if again {
        w::amount(
            ui,
            c,
            "For so long",
            "",
            &mut x.seconds,
            0.05,
            (0.05, 3600.0),
            " s",
        );
    } else {
        w::switch(
            ui,
            c,
            "Stays in the last pose",
            "Until the next animation",
            &mut x.hold,
        );
    }
}

fn words(ui: &mut Ui, c: &Palette, x: &mut Words, most: f32) {
    line(ui, c, "Who says it", "Nobody, for a title", &mut x.who);
    line(ui, c, "Words", "What is said", &mut x.text);
    w::amount(
        ui,
        c,
        "For so long",
        "",
        &mut x.seconds,
        0.05,
        (0.2, most.max(0.3)),
        " s",
    );
    let need = 1.0 + x.text.chars().count() as f32 * 0.055;
    if x.seconds < need {
        w::about(
            ui,
            c,
            &format!(
                "That is short. Most people need about {} s to read it",
                plain(need, 1)
            ),
        );
    }
}

fn noise(ui: &mut Ui, c: &Palette, doc: &Doc, s: &mut Noise) {
    let own = crate::studio::names(&doc.sounds())
        .into_iter()
        .map(|n| (n, "From the Music page".to_string()));
    let all: Vec<(String, String)> = own
        .chain(
            crate::sound::SOUNDS
                .iter()
                .map(|s| (s.name.to_string(), String::new())),
        )
        .collect();
    if let Some(k) = w::list(ui, c, "Sound", "", &s.name, &all) {
        s.name = all[k].0.clone();
    }
    w::slider(
        ui,
        c,
        "Volume",
        "",
        &mut s.volume,
        (0.0, 2.0),
        "",
        Some(0.8),
    );
}

fn event(ui: &mut Ui, c: &Palette, e: &mut Event) {
    line(ui, c, "Message", "Its name, such as gate_open", &mut e.send);
    let mut value = match &e.value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let old = value.clone();
    line(ui, c, "With it", "Nothing, a word or a number", &mut value);
    if value != old {
        // Only numbers, yes and no are more than words.
        let read = serde_json::from_str::<serde_json::Value>(&value)
            .ok()
            .filter(|v| v.is_number() || v.is_boolean());
        e.value = if value.is_empty() {
            serde_json::Value::Null
        } else {
            read.unwrap_or(value.into())
        };
    }
    w::about(
        ui,
        c,
        &format!(
            "A script hears it with on(\"{}\", function(value) ... end). It also arrives when the cutscene is skipped.",
            e.send
        ),
    );
}

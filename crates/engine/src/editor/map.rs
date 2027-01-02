//! The page for maps: a plan seen from above to paint on, the same place beside it as it will look, and what people need to know about it.
//! Everything here is a stroke or a setting of `plan::Drawing`, the same as AI tools send with the change `plan`.

use super::view::Lens;
use super::widgets::{self as w, Kind as Button, icon, look, plain};
use super::{Action, Editor, Facts, Next};
use crate::doc::Doc;
use crate::plan::draw::{Drawing, LAYOUTS, Mirror, line, rectangle};
use crate::plan::{self, CELL, Group, HIGHEST, KINDS, MOST, Plan, Trouble, build};
use crate::scene::{Environment, PlayerKind, Rgb, Scene};
use egui::{Align2, Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use glam::{IVec2, Vec3, ivec2};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hand {
    Brush,
    Rectangle,
    Fill,
    Raise,
    Lower,
    Pick,
    Name,
}
const HANDS: [(Hand, &str, &str, Key, &str); 7] = [
    (Hand::Brush, "Paint", "1", Key::Num1, icon::BRUSH),
    (Hand::Rectangle, "Rectangle", "2", Key::Num2, icon::FRAME),
    (Hand::Fill, "Fill everything that is the same", "3", Key::Num3, icon::LEVEL),
    (Hand::Raise, "Raise by a metre", "4", Key::Num4, icon::RAISE),
    (Hand::Lower, "Lower by a metre", "5", Key::Num5, icon::LOWER),
    (Hand::Pick, "Take what lies there", "6", Key::Num6, icon::POINTER),
    (Hand::Name, "Give a place a name", "7", Key::Num7, "M3 12l8-8h9v9l-8 8zM15.500 8h.01"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Show {
    Nothing,
    Ways,
    Sight,
}

/// Stairs that find out by themselves which way they go.
const STAIRS: plan::Kind = plan::Kind { letter: '/', name: "Stairs", about: "Stairs or a ramp between two heights. They turn by themselves to the higher side", group: Group::Ways };
const SIZES: [(i32, &str); 3] = [(18, "Small"), (26, "Medium"), (40, "Large")];

/// While a mouse button is down.
struct Running {
    first: IVec2,
    last: IVec2,
    /// What it paints, and to which height.
    kind: Option<char>,
    height: Option<i32>,
    whole: bool,
}

/// What was worked out about the drawing at this revision of the scene.
struct Known {
    revision: u64,
    d: Drawing,
    p: Plan,
    /// Seconds from the start.
    far: Vec<f32>,
    troubles: Vec<Trouble>,
    numbers: Map<String, Value>,
    /// Numbers that take longer wait until the mouse button is up.
    whole: bool,
}

pub struct Page {
    hand: Hand,
    kind: char,
    wide: i32,
    mirror: Mirror,
    show: Show,
    /// A light to work in, whatever the light of the game is.
    even: bool,
    group: Group,
    zoom: f32,
    /// Places from the middle of the map to the middle of the sheet.
    pan: Vec2,
    stroke: Option<Running>,
    hover: Option<IVec2>,
    /// What one sees from a place, at a revision.
    seen: Option<(u64, IVec2, Vec<bool>)>,
    known: Option<Known>,
    naming: Option<IVec2>,
    /// For a new map.
    layout: &'static str,
    place: String,
    size: i32,
    seed: u32,
    /// The scene that was seen from above once.
    visited: Option<String>,
    /// A new map, which may first need an answer about unsaved changes.
    wish: Option<Value>,
    /// Where the plan was drawn last.
    sheet: Rect,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            hand: Hand::Brush,
            kind: '.',
            wide: 1,
            mirror: Mirror::None,
            show: Show::Nothing,
            even: true,
            group: Group::Ground,
            zoom: 1.0,
            pan: Vec2::ZERO,
            stroke: None,
            hover: None,
            seen: None,
            known: None,
            naming: None,
            layout: "rooms",
            place: "dungeon".into(),
            size: 26,
            seed: 1,
            visited: None,
            wish: None,
            sheet: Rect::NOTHING,
        }
    }
}

#[cfg(test)]
impl Page {
    /// Every tool and tab once.
    pub fn turn_to(&mut self, i: usize) {
        self.hand = HANDS[i % HANDS.len()].0;
        self.group = [Group::Ground, Group::Ways, Group::Cover, Group::Game][i % 4];
        self.show = [Show::Nothing, Show::Ways, Show::Sight][i % 3];
    }
    /// Where a place is in the window.
    pub fn spot(&self, c: IVec2) -> Pos2 {
        Sheet::of(self.sheet, &self.known.as_ref().unwrap().d, self.zoom, self.pan).cell(c).center()
    }
    pub fn numbers(&self) -> (&Map<String, Value>, usize) {
        self.known.as_ref().map(|k| (&k.numbers, k.troubles.len())).unwrap()
    }
    pub fn take(&mut self, kind: char) {
        (self.hand, self.kind) = (Hand::Brush, kind);
    }
}

/// How a kind looks on the plan: its colour, and its picture.
fn sign(k: char) -> (Color32, &'static str) {
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (v, path) = match k {
        '#' => (0x6a6a72, icon::BLOCKS),
        '=' => (0xb9a88f, "M3 11l9-7 9 7M6 10v10h12V10"),
        ',' => (0x79b767, icon::PLANT),
        '~' => (0x3c9fc4, icon::SMOOTH),
        '/' => (0xd9a441, "M4 20h4v-4h4v-4h4V8h4V4"),
        '^' | '>' | 'v' | '<' => (0xd9a441, "M12 20V4M6 10l6-6 6 6"),
        'D' => (0x9c6b3f, "M6 21V4h12v17M4 21h16M14.500 12.500h.01"),
        'G' => (0x9c6b3f, "M4 21V9c0-7 16-7 16 0v12"),
        'W' => (0x67a9c9, "M5 5h14v14H5zM12 5v14M5 12h14"),
        'K' => (0xa3402f, icon::LOCK),
        'x' => (0xc08a4e, icon::BOX),
        'X' => (0xa9713a, icon::CUBE),
        's' => (0xa9713a, icon::BLOCKS),
        'b' => (0x8a8f98, "M3 9h18v7H3zM7 9l-3 5M13 9l-4 7M19 9l-4 7"),
        'l' => (0x8a8f98, "M3 9h18v9H3zM3 13.500h18M9 9v4.500M15 9v4.500M12 13.500V18"),
        'p' => (0x5f9d63, "M5 13h14l-2 7H7zM12 13V6M12 9c0-3 2-5 5-5 0 3-2 5-5 5zM12 11c0-2-2-4-5-4 0 2 2 4 5 4z"),
        'o' => (0x8a8f98, "M7 4h10M7 20h10M8.500 4v16M15.500 4v16"),
        'g' => (0x64748b, icon::GEAR),
        'r' => (0x9c6b3f, icon::TUBE),
        'c' => (0xb9853a, "M4 11c0-6 16-6 16 0v8H4zM4 12h16M12 11v3"),
        't' => (0x4d9152, "M12 21v-6M12 3l6 8h-3l3 4H6l3-4H6z"),
        'i' => (0xe8b23a, icon::LAMP),
        'S' => (0x35b25f, "M6 21V4M6 5h12l-3 4 3 4H6"),
        'T' => (0xf04a4a, "M6 21V4M6 5h12l-3 4 3 4H6"),
        'A' => (0x3d8bf5, ""),
        'B' => (0xf2762e, ""),
        'C' => (0x2fa98c, ""),
        'F' => (0xe0a91c, icon::STAR),
        '!' => (0x35a8b2, "M7 21V4l11 4-11 4"),
        '$' => (0xe0a91c, "M12 4a8 8 0 1 0 .01 0M12 8.500v7"),
        'k' => (0xe0a91c, "M8 8.500a4 4 0 1 0 .01 0M11 15l8-9M16 9.500l3 3"),
        'h' => (0xe2557a, "M12 20C2 13 4 5 8.500 5 11 5 12 8 12 8s1-3 3.500-3C20 5 22 13 12 20z"),
        'e' => (0xd0453b, "M5 5l12 12M19 5L7 17M4 15l5 5M20 15l-5 5"),
        'E' => (0x9a2e28, icon::SHIELD),
        'q' => (0xd0453b, icon::WIND),
        'm' => (0x8d56d6, icon::SPARK),
        'P' => (0x4c82d8, icon::PEOPLE),
        _ => (0xd9d4ca, icon::LAND),
    };
    (rgb(v), path)
}
fn named(k: char) -> &'static plan::Kind {
    if k == '/' { &STAIRS } else { plan::kind(k).unwrap_or(&KINDS[0]) }
}

/// Where the picture of the scene is on this page.
pub(super) fn screen(body: Rect, empty: bool) -> Rect {
    if empty { body } else { Rect::from_min_max(body.min + vec2(sheet(body) + 14.0, 0.0), body.max - vec2(314.0, 0.0)) }
}
/// How wide the plan is.
fn sheet(body: Rect) -> f32 {
    (body.width() * 0.4).clamp(330.0, 900.0)
}

/// The sheet of paper: where a place lies on it.
struct Sheet {
    one: f32,
    corner: Pos2,
}
impl Sheet {
    fn of(r: Rect, d: &Drawing, zoom: f32, pan: Vec2) -> Self {
        let one = ((r.width() - 20.0) / d.wide as f32).min((r.height() - 20.0) / d.high as f32).max(2.0) * zoom;
        Self { one, corner: r.center() - (vec2(d.wide as f32, d.high as f32) * 0.5 + pan) * one }
    }
    fn cell(&self, c: IVec2) -> Rect {
        Rect::from_min_size(self.corner + vec2(c.x as f32, c.y as f32) * self.one, Vec2::splat(self.one))
    }
    fn at(&self, p: Pos2) -> IVec2 {
        let v = (p - self.corner) / self.one;
        ivec2(v.x.floor() as i32, v.y.floor() as i32)
    }
}

/// A click that began and ended within one picture, as on slow computers, where the button never seems to be down.
fn tapped(ui: &Ui, a: &egui::Response) -> bool {
    (a.clicked() || a.secondary_clicked()) && ui.input(|i| i.pointer.any_pressed() && i.pointer.any_released())
}

impl Editor {
    /// Whether the scene is shown without roofs, which would hide everything from above, and in an even light.
    pub fn map_view(&self) -> (bool, bool) {
        if self.building() {
            return (false, self.bright());
        }
        let open = self.desk() == Some(super::Desk::Map);
        (open, open && self.map.even && self.map.known.is_some())
    }
    pub(super) fn no_map(&self, doc: &Doc) -> bool {
        !doc.scene.objects.iter().any(|o| o.data.get(plan::MARK).is_some_and(Value::is_object))
    }

    pub(super) fn map_keys(&mut self, ui: &Ui) {
        let hit = |k: Key| ui.ctx().input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let m = &mut self.map;
        for h in HANDS {
            if hit(h.3) {
                m.hand = h.0;
            }
        }
        for (k, by) in [(Key::OpenBracket, -1), (Key::CloseBracket, 1)] {
            if hit(k) {
                m.wide = (m.wide + by).clamp(1, 9);
            }
        }
        if hit(Key::M) {
            m.mirror = [Mirror::None, Mirror::Sides, Mirror::Ends, Mirror::Turn][(m.mirror as usize + 1) % 4];
        }
    }

    /// The end of a stroke, also when something else came between.
    pub(super) fn lift_pen(&mut self, doc: &mut Doc) {
        let Some(s) = self.map.stroke.take() else { return };
        if self.map.hand == Hand::Rectangle
            && let Some(d) = plan::known(&doc.scene)
        {
            let mut new = d.clone();
            new.set(&inside(&d, rectangle(s.first, s.last, false)), s.kind, s.height, self.map.mirror);
            self.redraw(doc, &d, &new);
        }
        doc.commit();
    }

    /// Build what changed. It belongs to the same undo step as everything since the last one.
    fn redraw(&mut self, doc: &mut Doc, old: &Drawing, new: &Drawing) -> bool {
        if old == new {
            return false;
        }
        let mut op = new.write();
        op["op"] = json!("plan");
        let done = doc.load_for(&[op]).and_then(|()| doc.edit_all_live(|s, l| plan::rebuild(s, plan::is_current(s).then_some(old), new, l)));
        done.map_err(|e| eprintln!("{e}")).is_ok()
    }
    /// A setting was changed by a button: one undo step.
    fn resolve(&mut self, doc: &mut Doc, old: &Drawing, new: &Drawing) {
        doc.commit();
        self.redraw(doc, old, new);
    }

    /// Look at the scene again if it changed.
    fn look_up(&mut self, doc: &Doc) {
        let busy = self.map.stroke.is_some();
        if self.map.known.as_ref().is_some_and(|k| k.revision == doc.revision && (k.whole || busy)) {
            return;
        }
        let Some(d) = plan::known(&doc.scene) else { return self.map.known = None };
        // Other changes in the scene leave the plan as it is.
        if let Some(k) = self.map.known.as_mut().filter(|k| k.d == d && (k.whole || busy)) {
            k.revision = doc.revision;
            return;
        }
        let (p, mut troubles) = Plan::of(&d);
        let start = [p.all_of('S'), p.all_of('T')].into_iter().find(|a| !a.is_empty()).unwrap_or_default();
        let far = p.seconds(&start, false);
        let numbers = if busy {
            self.map.known.take().map(|k| k.numbers).unwrap_or_default()
        } else {
            let (numbers, notes) = p.report();
            troubles.extend(notes);
            numbers
        };
        self.map.known = Some(Known { revision: doc.revision, d, p, far, troubles, numbers, whole: !busy });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn map_page(&mut self, ui: &mut Ui, body: Rect, head: Rect, doc: &mut Doc, facts: &Facts, actions: &mut Vec<Action>) {
        let c = self.colours;
        self.look_up(doc);
        let view = screen(body, self.map.known.is_none());
        if self.map.known.is_none() {
            self.fly_over(ui, view);
            self.beginning(ui, body, doc);
            self.head(ui, head, doc, actions);
            return;
        }
        if self.map.visited.as_ref() != Some(&doc.file) {
            self.map.visited = Some(doc.file.clone());
            (self.map.zoom, self.map.pan, self.map.naming) = (1.0, Vec2::ZERO, None);
            self.above();
        }
        self.map.hover = None;
        let paper = Rect::from_min_size(body.min, vec2(sheet(body), body.height()));
        let low = self.low(paper.width());
        let canvas = Rect::from_min_max(paper.min + vec2(0.0, 58.0), pos2(paper.right(), paper.bottom() - low - 10.0));
        self.map.sheet = canvas;
        w::float(ui, &c, paper, 28.0);
        self.pens(ui, Rect::from_min_size(paper.min, vec2(paper.width(), 58.0)));
        self.sheet(ui, canvas, doc);
        self.palette(ui, Rect::from_min_max(pos2(paper.left() + 14.0, canvas.bottom() + 8.0), paper.max - vec2(14.0, 12.0)));
        self.from_above(ui, view, doc);
        super::scene::speed(ui, &c, view.min + Vec2::splat(14.0), facts, actions);
        self.way_in(ui, pos2(view.center().x, view.bottom() - 62.0));
        let right = Rect::from_min_max(pos2(view.right() + 14.0, body.top()), body.max);
        w::float(ui, &c, right, 24.0);
        w::column(ui, "map settings", right.shrink(14.0), |ui| self.map_settings(ui, doc, actions));
        self.head(ui, head, doc, actions);
    }

    /// The tools over the plan.
    fn pens(&mut self, ui: &mut Ui, r: Rect) {
        let c = self.colours;
        let y = r.center().y;
        let mut x = r.left() + 32.0;
        for (hand, name, key, _, path) in HANDS {
            if w::tool(ui, &c, pos2(x, y), name, key, path, self.map.hand == hand) {
                self.map.hand = hand;
            }
            x += 41.0;
        }
        // How wide the brush is.
        if r.right() - x > 84.0 {
            let at = pos2(r.right() - 52.0, y);
            for (by, path, words, key) in [(-1, icon::MINIMISE, "Smaller brush", "["), (1, icon::PLUS, "Larger brush", "]")] {
                if w::tool(ui, &c, at + vec2(by as f32 * 32.0, 0.0), words, key, path, false) {
                    self.map.wide = (self.map.wide + by).clamp(1, 9);
                }
            }
            look::text(ui.painter(), at, Align2::CENTER_CENTER, &self.map.wide.to_string(), 15.0, 600.0, c.ink);
        }
    }

    fn across(&self, width: f32) -> usize {
        ((width - 28.0) / 84.0).floor().max(3.0) as usize
    }
    /// How much room the palette needs.
    fn low(&self, width: f32) -> f32 {
        let most = Self::tab(Group::Game).len().div_ceil(self.across(width));
        64.0 + most as f32 * 58.0
    }
    fn tab(g: Group) -> Vec<&'static plan::Kind> {
        let stairs = (g == Group::Ways).then_some(&STAIRS);
        stairs.into_iter().chain(KINDS.iter().filter(|k| k.group == g && plan::way_of(k.letter).is_none())).collect()
    }

    fn palette(&mut self, ui: &mut Ui, r: Rect) {
        let c = self.colours;
        ui.scope_builder(egui::UiBuilder::new().max_rect(r).id_salt("palette"), |ui| {
            w::calm_style(ui);
            w::choice(ui, &c, "", &mut self.map.group, &[(Group::Ground, "Ground"), (Group::Ways, "Ways"), (Group::Cover, "Things"), (Group::Game, "Game")]);
        });
        let n = self.across(r.width() + 28.0);
        let size = vec2((r.width() - 6.0 * (n as f32 - 1.0)) / n as f32, 52.0);
        for (i, k) in Self::tab(self.map.group).into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2((i % n) as f32 * (size.x + 6.0), 48.0 + (i / n) as f32 * 58.0), size);
            let a = look::tap(ui, k.name, q);
            let on = self.map.kind == k.letter && matches!(self.map.hand, Hand::Brush | Hand::Rectangle | Hand::Fill);
            let p = ui.painter();
            p.rect_filled(q, look::round(14.0), if on { c.main } else { look::hover(&c, c.fill, look::lit(ui, &a)) });
            picture(p, pos2(q.center().x, q.top() + 18.0), 24.0, k.letter);
            let ink = if on { c.on_main } else { c.ink };
            look::text(p, pos2(q.center().x, q.bottom() - 10.0), Align2::CENTER_CENTER, k.name, if k.name.len() > 11 { 10.5 } else { 12.0 }, 500.0, ink);
            look::focus(p, &a, q.shrink(2.0), 12.0);
            if a.clicked() {
                self.map.kind = k.letter;
                if !matches!(self.map.hand, Hand::Brush | Hand::Rectangle | Hand::Fill) {
                    self.map.hand = Hand::Brush;
                }
            }
            a.on_hover_ui(|ui| w::tip(ui, &c, k.about));
        }
    }

    /// Paint, wherever the mouse is: on the plan or in the place itself.
    fn pen(&mut self, doc: &mut Doc, c: IVec2, erase: bool) {
        let Some(k) = &self.map.known else { return };
        let d = &k.d;
        let begins = self.map.stroke.is_none();
        if begins {
            if !d.covers(c) {
                return;
            }
            let (level, up) = (d.level(c), |by: i32| Some((d.level(c) + by).clamp(0, HIGHEST)));
            let (kind, height) = match self.map.hand {
                Hand::Pick => {
                    let k = d.kind(c);
                    self.map.kind = if plan::way_of(k).is_some() { '/' } else { k };
                    self.map.group = named(self.map.kind).group;
                    self.map.hand = Hand::Brush;
                    return;
                }
                Hand::Name => {
                    self.map.naming = Some(c);
                    return;
                }
                Hand::Raise => (None, up(if erase { -1 } else { 1 })),
                Hand::Lower => (None, up(if erase { 1 } else { -1 })),
                _ if erase => (Some('#'), None),
                // New ground goes on at the height where the stroke began.
                _ => (Some(self.map.kind), (self.map.kind == '.' && d.kind(c) != '#').then_some(level)),
            };
            self.map.stroke = Some(Running { first: c, last: c, kind, height, whole: false });
        }
        let Some(s) = &mut self.map.stroke else { return };
        if !begins && s.last == c || s.whole {
            return;
        }
        let from = std::mem::replace(&mut s.last, c);
        let (kind, height) = (s.kind, s.height);
        let wide = self.map.wide - 1;
        let places = match self.map.hand {
            // That one waits for the end.
            Hand::Rectangle => return,
            Hand::Fill => {
                s.whole = true;
                d.same(c)
            }
            _ => line(from, c).into_iter().flat_map(|c| rectangle(c - wide / 2, c - wide / 2 + wide, false)).collect(),
        };
        let (old, mut new) = (d.clone(), d.clone());
        new.set(&inside(d, places), kind, height, self.map.mirror);
        self.redraw(doc, &old, &new);
        self.look_up(doc);
    }

    /// The plan, seen from above.
    fn sheet(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let a = ui.interact(r, ui.scope_id().with("plan"), Sense::click_and_drag());
        let (left, right, scroll) = ui.input(|i| (i.pointer.primary_down(), i.pointer.secondary_down(), i.smooth_scroll_delta().y));
        let Some(k) = &self.map.known else { return };
        let s = Sheet::of(r, &k.d, self.map.zoom, self.map.pan);
        if a.hovered() && scroll != 0.0 {
            let zoom = (self.map.zoom * (scroll * 0.004).exp()).clamp(1.0, 8.0);
            // What lies under the mouse stays there.
            if let Some(m) = a.hover_pos() {
                self.map.pan += (m - r.center()) * (1.0 / s.one - 1.0 / (s.one * zoom / self.map.zoom));
            }
            self.map.zoom = zoom;
        }
        if a.dragged_by(PointerButton::Middle) {
            self.map.pan -= a.drag_delta() / s.one;
        }
        let most = vec2(k.d.wide as f32, k.d.high as f32) * 0.5 * (1.0 - 1.0 / self.map.zoom);
        self.map.pan = self.map.pan.clamp(-most, most);
        let (quick, other) = (tapped(ui, &a), a.secondary_clicked());
        let held = (left || right) && a.is_pointer_button_down_on() || quick;
        if let Some(m) = a.interact_pointer_pos().filter(|_| held).or(a.hover_pos()) {
            let c = s.at(m);
            self.map.hover = k.d.covers(c).then_some(c);
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            if held {
                self.pen(doc, c, if quick { other } else { right && !left });
            }
        }
        if !left && !right {
            self.lift_pen(doc);
            self.look_up(doc);
        }
        self.draw(ui, r);
    }

    fn draw(&mut self, ui: &Ui, r: Rect) {
        let c = self.colours;
        let m = &mut self.map;
        let Some(k) = &m.known else { return };
        let (d, s) = (&k.d, Sheet::of(r, &k.d, m.zoom, m.pan));
        let p = ui.painter().with_clip_rect(r);
        let (solid, free) = if c.dark { (Color32::from_rgb(0x26, 0x26, 0x2b), Color32::from_rgb(0x6d, 0x69, 0x62)) } else { (Color32::from_rgb(0xe9, 0xe7, 0xe3), Color32::from_rgb(0xfb, 0xf8, 0xf1)) };
        let high = if c.dark { Color32::from_rgb(0xe8, 0xc8, 0x92) } else { Color32::from_rgb(0xe6, 0xa8, 0x56) };
        let whole = s.cell(IVec2::ZERO).union(s.cell(ivec2(d.wide - 1, d.high - 1)));
        p.rect_filled(whole, 0.0, solid);
        let grid = Stroke::new(1.0, c.ink.gamma_multiply(if s.one > 9.0 { 0.07 } else { 0.0 }));
        for x in 0..=d.wide {
            p.vline(whole.left() + x as f32 * s.one, whole.y_range(), grid);
        }
        for y in 0..=d.high {
            p.hline(whole.x_range(), whole.top() + y as f32 * s.one, grid);
        }
        if m.show == Show::Sight
            && let Some(h) = m.hover.filter(|h| k.p.open(*h))
            && !m.seen.as_ref().is_some_and(|s| (s.0, s.1) == (k.revision, h))
        {
            m.seen = Some((k.revision, h, k.p.all().map(|c| k.p.open(c) && k.p.sees(h, c)).collect()));
        }
        let longest = k.far.iter().copied().filter(|f| f.is_finite()).fold(1.0, f32::max);
        for (i, at) in k.p.all().enumerate() {
            let (kind, q) = (d.kinds[i], s.cell(at));
            if kind == '#' || !q.intersects(r) {
                continue;
            }
            let (color, path) = sign(kind);
            let level = d.levels[i] as f32 / HIGHEST as f32;
            let ground = look::mix(free, high, (level * 1.4).min(1.0));
            let ground = match kind {
                '.' => ground,
                '=' | ',' | '~' | 'A' | 'B' | 'C' => look::mix(ground, color, 0.75),
                k if plan::is_opening(k) => look::mix(solid, color, 0.55),
                _ => ground,
            };
            let ground = match m.show {
                Show::Ways if k.far[i].is_finite() => look::mix(w::LEAF, w::RED, k.far[i] / longest),
                Show::Sight if m.seen.as_ref().is_some_and(|s| s.2.get(i) == Some(&true)) => look::mix(ground, look::ORANGE, 0.6),
                _ => ground,
            };
            p.rect_filled(q, 0.0, ground);
            if s.one < 7.0 {
                if !path.is_empty() && !matches!(kind, '.' | ',' | '=' | '~') {
                    p.rect_filled(q.shrink(s.one * 0.15), 1.0, color);
                }
                continue;
            }
            if d.levels[i] > 0 && s.one > 17.0 && kind == '.' {
                look::text(&p, q.center(), Align2::CENTER_CENTER, &d.levels[i].to_string(), s.one * 0.42, 550.0, Color32::from_black_alpha(110));
            }
            match kind {
                '.' | ',' | '=' | '~' => {}
                'A' | 'B' | 'C' => {
                    look::text(&p, q.center(), Align2::CENTER_CENTER, &kind.to_string(), s.one * 0.6, 700.0, Color32::WHITE);
                }
                _ => match plan::way_of(kind) {
                    Some(way) => steps(&p, q, way),
                    None => picture(&p, q.center(), s.one * 0.86, kind),
                },
            }
        }
        // An edge where somebody would fall, and a strong line around everything.
        for at in k.p.all().filter(|c| k.p.open(*c)) {
            let q = s.cell(at);
            for (side, line) in [(ivec2(1, 0), [q.right_top(), q.right_bottom()]), (ivec2(0, 1), [q.left_bottom(), q.right_bottom()]), (ivec2(-1, 0), [q.left_top(), q.left_bottom()]), (ivec2(0, -1), [q.left_top(), q.right_top()])] {
                let o = at + side;
                if !k.p.open(o) {
                    p.line_segment(line, Stroke::new((s.one * 0.12).clamp(1.5, 4.0), c.ink));
                } else if (side.x > 0 || side.y > 0) && (!k.p.goes(at, side) || !k.p.goes(o, -side)) && !plan::is_opening(k.p.kind(at)) && !plan::is_opening(k.p.kind(o)) {
                    p.line_segment(line, Stroke::new(2.0, look::mix(high, c.ink, 0.55)));
                }
            }
        }
        for t in &k.troubles {
            for at in &t.places {
                p.rect_stroke(s.cell(*at).shrink(1.0), 3.0, Stroke::new(2.0, w::RED), StrokeKind::Inside);
            }
        }
        for (name, at) in &d.names {
            let g = look::galley(&p, name, 12.5, 600.0, Color32::WHITE, f32::INFINITY);
            let b = Rect::from_center_size(s.cell(*at).center(), g.size() + vec2(14.0, 6.0));
            p.rect_filled(b, 10.0, Color32::from_black_alpha(180));
            p.galley(b.min + vec2(7.0, 3.0), g, Color32::WHITE);
        }
        if let Some(n) = m.naming.filter(|_| m.hand == Hand::Name) {
            p.rect_stroke(s.cell(n), 3.0, Stroke::new(3.0, look::ORANGE), StrokeKind::Outside);
        }
        if let Some(h) = m.hover {
            for c in m.under(h) {
                p.rect_stroke(s.cell(c), 3.0, Stroke::new(2.0, look::ORANGE), StrokeKind::Inside);
            }
            for c in m.under(h).into_iter().map(|c| d.other(c, m.mirror)).filter(|_| m.mirror != Mirror::None) {
                p.rect_stroke(s.cell(c), 3.0, Stroke::new(1.5, look::ORANGE.gamma_multiply(0.6)), StrokeKind::Inside);
            }
            let words = k.about(h);
            let g = look::galley(&p, &words, 12.5, 500.0, Color32::WHITE, f32::INFINITY);
            let b = Rect::from_min_size(pos2(r.left() + 12.0, r.bottom() - 34.0), g.size() + vec2(20.0, 10.0));
            p.rect_filled(b, 13.0, Color32::from_black_alpha(190));
            p.galley(b.min + vec2(10.0, 5.0), g, Color32::WHITE);
        }
    }

    /// The place itself: fly around in it, and paint on it too.
    fn from_above(&mut self, ui: &mut Ui, r: Rect, doc: &mut Doc) {
        let a = self.fly_over(ui, r);
        let Some(k) = &self.map.known else { return };
        let lens = Lens { view: self.view(), rect: r };
        let held = (ui.input(|i| i.pointer.primary_down()) && a.is_pointer_button_down_on() || a.clicked() && tapped(ui, &a)) && !self.flying;
        if let Some(m) = a.interact_pointer_pos().filter(|_| held).or(a.hover_pos()).filter(|_| !self.flying) {
            let ray = lens.ray(m);
            if let Some(c) = k.hit(ray.from, ray.dir) {
                self.map.hover = Some(c);
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                if held {
                    self.pen(doc, c, false);
                }
            }
        }
        let m = &self.map;
        let Some(k) = &m.known else { return };
        let p = ui.painter().with_clip_rect(r);
        let around = |c: IVec2, line: Stroke| {
            let at = k.p.at(c) * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * (k.top(c) + 0.06);
            let all = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| at + Vec3::new(x, 0.0, z) * CELL * 0.48);
            for i in 0..4 {
                if let Some(l) = lens.line(all[i], all[(i + 1) % 4]) {
                    p.line_segment(l, line);
                }
            }
        };
        for c in k.troubles.iter().flat_map(|t| t.places.iter().take(80)) {
            around(*c, Stroke::new(2.0, w::RED));
        }
        if let Some(h) = m.hover {
            for c in m.under(h) {
                around(c, Stroke::new(2.5, look::ORANGE));
                if m.mirror != Mirror::None {
                    around(k.d.other(c, m.mirror), Stroke::new(1.5, look::ORANGE.gamma_multiply(0.7)));
                }
            }
        }
        if self.flying {
            let words = format!("WASD to fly, Q and E for down and up, Shift for faster: {} m/s", plain(self.speed, 1));
            look::text(&p, pos2(r.center().x, r.bottom() - 24.0), Align2::CENTER_CENTER, &words, 13.5, 500.0, Color32::WHITE);
        }
    }

    /// Look and fly around with the right button and the wheel.
    fn fly_over(&mut self, ui: &mut Ui, r: Rect) -> egui::Response {
        let a = ui.interact(r, ui.scope_id().with("above"), Sense::click_and_drag());
        let (right, scroll) = ui.input(|i| (i.pointer.secondary_pressed(), i.smooth_scroll_delta().y));
        if a.hovered() && right && self.map.stroke.is_none() {
            (self.flying, self.glide) = (true, None);
        }
        if a.hovered() && scroll != 0.0 {
            self.glide = None;
            self.eye += self.view().rot * Vec3::NEG_Z * scroll * 0.0025 * self.eye.y.abs().clamp(6.0, 200.0);
        }
        if a.dragged_by(PointerButton::Middle) {
            let d = a.drag_delta();
            self.glide = None;
            self.look(-d.x * 0.003, -d.y * 0.003);
        }
        a
    }

    /// Glide to where the whole map can be seen.
    fn above(&mut self) {
        let Some(k) = &self.map.known else { return };
        let (w, h) = k.d.metres();
        // So far away that both sides fit, also in a narrow view.
        let open = (self.fov * 0.5).tan();
        let aspect = if self.view.height() > 1.0 { self.view.aspect_ratio() } else { 1.0 };
        let far = ((w * 0.5 + 4.0) / (open * aspect) + h * 0.2).max((h * 0.5 + 6.0) / open);
        let at = Vec3::new(0.0, 0.0, h * 0.02);
        self.glide_from(at + Vec3::new(0.0, 0.9, 0.44) * far, at);
    }
    fn glide_from(&mut self, eye: Vec3, at: Vec3) {
        let d = at - eye;
        let (yaw, pitch) = ((-d.x).atan2(-d.z), d.normalize_or(Vec3::NEG_Y).y.asin());
        self.speed = self.speed.max(18.0);
        self.glide_to(eye, glam::Quat::from_rotation_y(yaw) * glam::Quat::from_rotation_x(pitch));
    }

    fn map_settings(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        let c = self.colours;
        let Some(old) = self.map.known.as_ref().map(|k| k.d.clone()) else { return };
        let mut d = old.clone();
        if let Some(at) = self.map.naming.filter(|_| self.map.hand == Hand::Name) {
            w::title(ui, &c, "Name of this place");
            let mut name = d.names.iter().find(|n| n.1 == at).map_or(String::new(), |n| n.0.clone());
            if w::text(ui, &c, "Name", "Maps and displays of a game can show it", &mut name, "none", "") {
                d.names.retain(|n| n.1 != at);
                if !name.trim().is_empty() {
                    d.names.push((name.chars().take(40).collect(), at));
                }
            }
            w::gap_line(ui, &c);
        }
        self.facts_of(ui);
        w::section(ui, &c, "What it is built of", icon::BLOCKS, true, |ui| {
            let all: Vec<(usize, &str)> = build::places().iter().enumerate().map(|(i, p)| (i, p.label.as_str())).collect();
            let mut i = build::places().iter().position(|p| p.name == d.place).unwrap_or(0);
            if w::choice(ui, &c, "", &mut i, &all) {
                (d.place, d.closed) = (build::places()[i].name.clone(), build::places()[i].closed);
            }
            w::about(ui, &c, &build::places()[i].about);
            w::switch(ui, &c, "A ceiling over everything", "For caves and halls. It is left out of this view, and there in the game", &mut d.closed);
            if w::wide(ui, &c, "Other decoration", Some(icon::DICE), Button::Plain) {
                d.seed = d.seed % 9999 + 1;
            }
            if w::wide(ui, &c, "Light and sky that fit", Some(icon::SUN), Button::Plain) {
                let done = doc.graphics_style(&build::places()[i].style).map(|e| doc.edit_environment(e));
                actions.extend(done.err().map(Action::Note));
            }
        });
        w::section(ui, &c, "Mirror while painting", icon::SPLIT, true, |ui| {
            w::choice(ui, &c, "", &mut self.map.mirror, &[(Mirror::None, "Off"), (Mirror::Sides, "Sides"), (Mirror::Ends, "Ends"), (Mirror::Turn, "Turned")]);
            w::about(ui, &c, "Fair maps for two teams are the same from both sides. The other side gets the start and the goal of the other team.");
            if self.map.mirror != Mirror::None && w::wide(ui, &c, "Mirror all of it now", Some(icon::COPY), Button::Plain) {
                d.mirror(self.map.mirror);
            }
        });
        w::section(ui, &c, "What you see", icon::EYE, true, |ui| {
            w::choice(ui, &c, "", &mut self.map.show, &[(Show::Nothing, "Plan"), (Show::Ways, "Distance"), (Show::Sight, "Sight")]);
            match self.map.show {
                Show::Nothing => {}
                Show::Ways => w::about(ui, &c, "Green is near the start, and red is far. What has no colour can't be reached."),
                Show::Sight => w::about(ui, &c, "Point at a place to see in orange what somebody there can see."),
            }
            w::switch(ui, &c, "Bright light to work in", "Dark places can be seen well while you paint. The game keeps its own light", &mut self.map.even);
        });
        w::section(ui, &c, "Size", icon::SIZE, false, |ui| {
            let most = MOST as f32;
            let (mut wide, mut high) = (d.wide as f32, d.high as f32);
            w::slider(ui, &c, "Wide", "Places of 4 metres, from west to east", &mut wide, (3.0, most), "", None);
            w::slider(ui, &c, "Long", "Places of 4 metres, from north to south", &mut high, (3.0, most), "", None);
            let (wide, high) = (wide.round() as i32, high.round() as i32);
            if (wide, high) != (d.wide, d.high) {
                d = d.resized(wide, high);
            }
            w::about(ui, &c, &format!("{} x {} metres. The middle stays in the middle.", d.wide * 4, d.high * 4));
        });
        w::section(ui, &c, "Player", icon::PEOPLE, false, |ui| {
            let mut kind = doc.scene.player.kind;
            if w::choice(ui, &c, "", &mut kind, &[(PlayerKind::FirstPerson, "Own eyes"), (PlayerKind::ThirdPerson, "From behind"), (PlayerKind::TopDown, "From above")]) {
                let done = doc.edit(|s, _| {
                    s.player.kind = kind;
                    Ok(())
                });
                actions.extend(done.err().map(Action::Note));
            }
        });
        w::section(ui, &c, "Begin with another plan", icon::AGAIN, false, |ui| {
            let mut i = LAYOUTS.iter().position(|l| l.0 == self.map.layout).unwrap_or(0);
            let all: Vec<(usize, &str)> = LAYOUTS.iter().enumerate().map(|(i, l)| (i, l.1)).collect();
            w::choice(ui, &c, "", &mut i, &all);
            self.map.layout = LAYOUTS[i].0;
            w::about(ui, &c, &w::spoken(LAYOUTS[i].2));
            if w::wide(ui, &c, "Draw a new one", Some(icon::DICE), Button::Plain) {
                self.map.seed = self.map.seed % 9999 + 1;
                match Drawing::layout(self.map.layout, self.map.seed, d.wide, d.high) {
                    Ok(new) => d = Drawing { place: d.place.clone(), colours: d.colours.clone(), closed: d.closed, ..new },
                    Err(e) => actions.push(Action::Note(e)),
                }
            }
            w::about(ui, &c, "It takes the place of this plan. Undo brings the old one back.");
        });
        if d != old {
            // Pulling at a slider is one undo step, and so is one press.
            if ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input() { self.redraw(doc, &old, &d); } else { self.resolve(doc, &old, &d) }
        }
    }

    /// What matters in a map, in a few words, and what is wrong with it.
    fn facts_of(&mut self, ui: &mut Ui) {
        let c = self.colours;
        let Some(k) = &self.map.known else { return };
        let mut fly = None;
        for (i, t) in k.troubles.iter().enumerate().take(5) {
            // The places themselves are marked, so nobody has to read where they are.
            let words = t.words.split(", as [row, place]").next().unwrap_or("");
            let g = look::galley(ui.painter(), &w::spoken(words), 13.0, 450.0, c.ink, ui.available_width() - 44.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 16.0), Sense::hover());
            let a = look::tap(ui, &format!("Trouble {i}"), r);
            let p = ui.painter();
            p.rect_filled(r, look::round(12.0), look::mix(c.panel, w::RED, 0.12 + 0.08 * look::lit(ui, &a)));
            look::icon(p, "M12 4v10M12 18.500v.5", pos2(r.left() + 18.0, r.center().y), 18.0, 2.6, w::RED);
            p.galley(r.min + vec2(34.0, 8.0), g, c.ink);
            if a.clicked() {
                fly = t.places.first().map(|at| k.p.at(*at));
            }
        }
        if k.troubles.is_empty() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, look::round(12.0), look::mix(c.panel, w::LEAF, 0.16));
            look::icon(p, icon::CHECK, pos2(r.left() + 18.0, r.center().y), 17.0, 2.4, w::LEAF);
            look::text(p, pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, "Everything can be reached", 13.5, 500.0, c.ink);
        }
        let number = |v: &Value| v.as_f64().map(|n| plain(n as f32, 1));
        let mut rows: Vec<(String, String)> = vec![];
        for g in k.numbers.get("goals").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(a), Some(name)) = (number(&g["attackers_seconds"]), g["goal"].as_str()) {
                rows.push((format!("Way to {name}"), number(&g["defenders_seconds"]).map_or(format!("{a} s"), |d| format!("{a} s, defenders {d} s"))));
            }
        }
        for (field, name, unit) in [("both_sides_meet_after_seconds", "Both sides meet after", " s"), ("seconds_to_the_finish", "Way to the finish", " s"), ("seconds_to_the_furthest_place", "Furthest place", " s"), ("enemies", "Enemies", ""), ("coins", "Coins", "")] {
            if let Some(v) = k.numbers.get(field).and_then(number) {
                rows.push((name.into(), format!("{v}{unit}")));
            }
        }
        if let Some(v) = k.numbers.get("longest_view").and_then(|v| number(&v["metres"])) {
            rows.push(("Furthest view".into(), format!("{v} m")));
        }
        for (name, v) in rows {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
            look::text(ui.painter(), pos2(r.left() + 4.0, r.center().y), Align2::LEFT_CENTER, &name, 13.5, 420.0, c.muted);
            look::text(ui.painter(), pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, &v, 13.5, 600.0, c.ink);
        }
        if let Some(at) = fly {
            self.glide_from(at + Vec3::new(0.0, 16.0, 13.0), at);
        }
    }

    /// Nothing is drawn yet: what should it be?
    fn beginning(&mut self, ui: &mut Ui, body: Rect, doc: &mut Doc) {
        let c = self.colours;
        let r = Rect::from_center_size(body.center(), vec2(640.0f32.min(body.width() - 20.0), 690.0f32.min(body.height() - 20.0)));
        let p = w::float(ui, &c, r, 30.0);
        look::tile(&p, &c, Rect::from_center_size(r.min + vec2(50.0, 48.0), Vec2::splat(46.0)), icon::MAP, look::HOT);
        look::text(&p, r.min + vec2(88.0, 38.0), Align2::LEFT_CENTER, "Make a map", 22.0, 600.0, c.ink);
        look::text(&p, r.min + vec2(88.0, 61.0), Align2::LEFT_CENTER, "Paint on a plan, and a whole place grows beside it.", 14.0, 400.0, c.muted);
        let mut wish = None;
        w::column(ui, "new map", Rect::from_min_max(r.min + vec2(26.0, 92.0), r.max - vec2(26.0, 84.0)), |ui| {
            let m = &mut self.map;
            let all: Vec<(&str, &str)> = LAYOUTS.iter().map(|l| (l.0, l.1)).collect();
            if w::choice(ui, &c, "Begin with", &mut m.layout, &all) {
                m.seed += 1;
            }
            w::about(ui, &c, &w::spoken(LAYOUTS.iter().find(|l| l.0 == m.layout).map_or("", |l| l.2)));
            let mut i = build::places().iter().position(|p| p.name == m.place).unwrap_or(0);
            let all: Vec<(usize, &str)> = build::places().iter().enumerate().map(|(i, p)| (i, p.label.as_str())).collect();
            w::choice(ui, &c, "Built of", &mut i, &all);
            m.place = build::places()[i].name.clone();
            w::about(ui, &c, &build::places()[i].about);
            w::choice(ui, &c, "Size", &mut m.size, &SIZES);
            // What it will be, in small.
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), (ui.available_height() - 16.0).max(120.0)), Sense::hover());
            small(ui, &c, q, m.layout, m.seed, m.size);
            if w::tool(ui, &c, q.right_top() + vec2(-22.0, 22.0), "Another one", "", icon::DICE, false) {
                m.seed = m.seed % 9999 + 1;
            }
        });
        let (a, q) = look::pill(ui, &c, pos2(r.left() + 26.0, r.bottom() - 70.0), false, 46.0, Button::Hot, Some(icon::MAP), "Make it");
        let (b, _) = look::pill(ui, &c, pos2(q.right() + 10.0, r.bottom() - 70.0), false, 46.0, Button::Plain, None, "Put it into this scene");
        if a.clicked() || b.clicked() {
            let m = &self.map;
            wish = Some(json!({ "op": "plan", "layout": m.layout, "place": m.place, "seed": m.seed, "size": { "places": m.size, "rows": m.size * 5 / 6 }, "here": b.clicked() }));
        }
        if let Some(mut op) = wish {
            if op["here"] == true {
                op.as_object_mut().map(|o| o.remove("here"));
                let done = doc.load_for(std::slice::from_ref(&op)).and_then(|()| doc.edit(|s, l| plan::change(s, &op, l)));
                if let Err(e) = done {
                    self.say(ui.ctx(), &e);
                }
            } else {
                op.as_object_mut().map(|o| o.remove("here"));
                self.map.wish = Some(op);
            }
        }
    }

    pub(super) fn map_wish(&mut self) -> Option<Next> {
        self.map.wish.take().map(Next::Map)
    }
    /// A scene of its own for a new map, with the light that fits.
    pub(super) fn new_map(&mut self, doc: &mut Doc, op: &Value, actions: &mut Vec<Action>) {
        let place = op["place"].as_str().unwrap_or("plain");
        let layout = op["layout"].as_str().unwrap_or("empty");
        let done = build::place(place).and_then(|p| {
            let environment = doc.graphics_style(&p.style)?;
            let (kind, name) = if matches!(layout, "arena" | "teams") { (PlayerKind::FirstPerson, "Arena") } else { (PlayerKind::ThirdPerson, "My map") };
            let mut scene = Scene { name: name.into(), environment, objects: vec![], ..Default::default() };
            scene.player.kind = kind;
            doc.take_scene(scene, "map")?;
            doc.load_for(std::slice::from_ref(op))?;
            doc.edit(|s, l| plan::change(s, op, l))
        });
        self.map.visited = None;
        if let Err(e) = done {
            actions.push(Action::Note(format!("The map could not be made: {e}")));
        }
    }
}

/// The look of a scene, but bright and clear.
pub fn even_light(e: &Environment) -> Environment {
    let grey = Rgb::hex;
    Environment {
        sun_turn: 35.0, sun_height: 56.0, sun_strength: 3.0, sun_color: grey(0xfff4e6), sky_strength: 1.1, sky_top: grey(0x8fa6c0), sky_horizon: grey(0xc4ccd2), sky_ground: grey(0x8a8680),
        ambient: grey(0xdfe6ee), ambient_strength: e.ambient_strength.max(0.9), mist_density: 0.0, haze: 0.0, shafts: 0.0, dust: 0.0, exposure: 1.0, vignette: 0.0, adapt: 0.0, stars: 0.0, rain: 0.0, ..e.clone()
    }
}

fn inside(d: &Drawing, all: Vec<IVec2>) -> Vec<IVec2> {
    all.into_iter().filter(|c| d.covers(*c)).collect()
}

impl Page {
    /// The places that a click here would change.
    fn under(&self, h: IVec2) -> Vec<IVec2> {
        let Some(k) = &self.known else { return vec![] };
        let all = match (self.hand, &self.stroke) {
            (Hand::Rectangle, Some(s)) => rectangle(s.first, h, true),
            (Hand::Brush | Hand::Raise | Hand::Lower, _) => rectangle(h - (self.wide - 1) / 2, h - (self.wide - 1) / 2 + self.wide - 1, true),
            _ => vec![h],
        };
        inside(&k.d, all)
    }
}

impl Known {
    /// A place in words.
    fn about(&self, c: IVec2) -> String {
        let mut all = vec![named(self.d.kind(c)).name.to_string()];
        if self.d.level(c) > 0 && self.p.open(c) {
            all.push(format!("{} m high", self.d.level(c)));
        }
        if let Some(s) = self.p.index(c).map(|i| self.far[i]).filter(|s| s.is_finite() && *s > 0.0) {
            all.push(format!("{} s from the start", plain(s, 1)));
        }
        all.push(format!("row {}, place {}", c.y, c.x));
        all.join("  ·  ")
    }
    /// How high the top of a place is.
    fn top(&self, c: IVec2) -> f32 {
        if self.p.open(c) {
            return self.p.level(c) as f32;
        }
        // Solid places that nobody comes near are only flat ground.
        let near = plan::SIDES.iter().filter(|s| self.p.open(c + **s)).map(|s| self.p.level(c + *s)).max();
        near.map_or(0.0, |l| l as f32 + 3.95)
    }
    /// The place that is hit first on this way.
    fn hit(&self, from: Vec3, dir: Vec3) -> Option<IVec2> {
        (0..1600).map(|i| from + dir * i as f32 * 0.25).find_map(|p| {
            let c = self.p.place(glam::vec2(p.x, p.z));
            (self.d.covers(c) && p.y <= self.top(c)).then_some(Some(c)).or((p.y < 0.0).then_some(None))
        })?
    }
}

/// A kind as a small picture.
fn picture(p: &egui::Painter, at: Pos2, size: f32, kind: char) {
    let (color, path) = sign(kind);
    p.rect_filled(Rect::from_center_size(at, Vec2::splat(size)), size * 0.28, color);
    let ink = if look_light(color) { Color32::from_black_alpha(210) } else { Color32::WHITE };
    if path.is_empty() {
        look::text(p, at, Align2::CENTER_CENTER, &kind.to_string(), size * 0.66, 700.0, ink);
    } else {
        look::icon(p, path, at, size * 0.72, (size * 0.08).clamp(1.0, 2.0), ink);
    }
}
fn look_light(c: Color32) -> bool {
    c.r() as u32 * 3 + c.g() as u32 * 6 + c.b() as u32 > 1750
}

/// Stairs, with an arrow to where they go up.
fn steps(p: &egui::Painter, q: Rect, way: IVec2) {
    let (color, _) = sign('/');
    p.rect_filled(q, 0.0, color);
    let (d, side) = (vec2(way.x as f32, way.y as f32) * q.width(), vec2(way.y as f32, -way.x as f32) * q.width());
    let m = q.center();
    for i in 0..4 {
        let at = m + d * (i as f32 * 0.25 - 0.375);
        p.line_segment([at - side * 0.5, at + side * 0.5], Stroke::new(1.0, Color32::from_black_alpha(60)));
    }
    let line = Stroke::new((q.width() * 0.09).clamp(1.2, 3.0), Color32::from_black_alpha(200));
    p.line_segment([m - d * 0.3, m + d * 0.3], line);
    p.line_segment([m + d * 0.3, m + side * 0.2 + d * 0.05], line);
    p.line_segment([m + d * 0.3, m - side * 0.2 + d * 0.05], line);
}

/// A layout in small, before it is made.
fn small(ui: &Ui, c: &look::Palette, r: Rect, layout: &'static str, seed: u32, size: i32) {
    let p = ui.painter();
    p.rect_filled(r, look::round(16.0), c.fill);
    let id = egui::Id::unique("small map");
    let key = (layout, seed, size);
    let have = ui.data(|d| d.get_temp::<((&'static str, u32, i32), std::sync::Arc<Drawing>)>(id)).filter(|h| h.0 == key);
    let d = match have {
        Some(h) => h.1,
        None => {
            let Ok(d) = Drawing::layout(layout, seed, size, size * 5 / 6) else { return };
            let d = std::sync::Arc::new(d);
            ui.data_mut(|m| m.insert_temp(id, (key, d.clone())));
            d
        }
    };
    let s = Sheet::of(r, &d, 1.0, Vec2::ZERO);
    for (i, k) in d.kinds.iter().enumerate().filter(|(_, k)| **k != '#') {
        let q = s.cell(ivec2(i as i32 % d.wide, i as i32 / d.wide));
        p.rect_filled(q, 0.0, look::mix(c.panel, sign('/').0, d.levels[i] as f32 * 0.18));
        if *k != '.' {
            p.rect_filled(q.shrink(s.one * 0.12), s.one * 0.2, sign(*k).0);
        }
    }
}

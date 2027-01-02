//! The controls of every menu: the bar of pages at the left, buttons, lists and questions. Everything is in
//! units of a screen of 1080 lines and drawn with the fonts of the game. The rows of a list are in rows.rs.
use super::desk::{Cursor, Desk, Id};
use super::typing::{Clipboard, Look as Field, Typing};
use crate::ui::game::art::{Face, HudArt, HudColor, HudImage, HudSound, color};
use crate::ui::game::shapes::{ORANGE, RED, blend};
use crate::ui::list::{At, rgba};
use std::collections::HashMap;

pub const fn lin(v: u32) -> f32 {
    LINEAR[v as usize & 255]
}

const LINEAR: [f32; 256] = {
    // the curve of the screen, which has no function that runs while compiling: x^2.4 as x^2 times the fifth root of x^2
    let mut r = [0.0; 256];
    let mut k = 0;
    while k < 256 {
        let c = k as f64 / 255.0;
        r[k] = if c <= 0.04045 {
            (c / 12.92) as f32
        } else {
            let x = (c + 0.055) / 1.055;
            let square = x * x;
            let (mut root, mut n) = (1.0f64, 0);
            while n < 40 {
                let four = root * root * root * root;
                root = (4.0 * root + square / four) / 5.0;
                n += 1;
            }
            (square * root) as f32
        };
        k += 1;
    }
    r
};

/// From 0xRRGGBB, as the web writes it.
pub const fn hex(rgb: u32, alpha: f32) -> HudColor {
    color(lin(rgb >> 16), lin(rgb >> 8), lin(rgb), alpha)
}
pub use crate::ui::game::shapes::{bone, ink};
/// What is chosen, and the one thing to press next.
pub const fn accent(alpha: f32) -> HudColor {
    color(ORANGE.r, ORANGE.g, ORANGE.b, alpha)
}
pub const fn red(alpha: f32) -> HudColor {
    color(RED.r, RED.g, RED.b, alpha)
}
pub const fn light(alpha: f32) -> HudColor {
    color(1.0, 1.0, 1.0, alpha)
}

/// The bar of pages, and how wide it is where there is only room for its signs.
const BAR: f32 = 236.0;
const SMALL_BAR: f32 = 84.0;
/// Screens narrower than this get the small one.
const ROOMY: f32 = 1700.0;
/// Between the bar and what is in the page.
const IN: f32 = 44.0;
/// The column of buttons next to the list.
const SIDE_WIDE: f32 = 320.0;
const EDGE: f32 = 56.0;
const SIDE_TOP: f32 = 176.0;
/// Of the corners of cards, and of what is pressed.
pub const ROUND: f32 = 14.0;
pub const SOFT: f32 = 10.0;

pub const TOP: f32 = 128.0;
pub const UNDER_SUBTABS: f32 = 176.0;
pub const BOTTOM: f32 = 1030.0;

/// What stays as it is when capitals become plain words.
const KEPT: [&str; 7] = ["FPS", "HUD", "MVP", "ADS", "SMG", "SMGs", "VSync"];

/// The names in the code are in capitals; people read them as words.
pub fn plain(text: &str) -> String {
    if text.chars().any(char::is_lowercase) {
        return text.into();
    }
    let mut first = true;
    let words = text.split(' ').map(|w| {
        if let Some(k) = KEPT.iter().find(|k| k.eq_ignore_ascii_case(w)) {
            first = false;
            return (*k).to_string();
        }
        let w = w.to_lowercase();
        if !std::mem::take(&mut first) {
            return w;
        }
        let mut c = w.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    });
    words.collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// The one that matters most.
    Main,
    /// There is nothing left to press.
    Done,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Touch {
    over: f32,
    held: f32,
    is_over: bool,
    frame: u64,
}

pub(super) struct Part {
    pub window: usize,
    pub from: usize,
}

/// Until when something answers to the mouse, from 0 to 1. They come and go in a moment.
#[derive(Default)]
struct Body {
    key: String,
    since: f64,
    frame: u64,
    grows: bool,
    keeps_subtabs: bool,
    leaves: f32,
}

pub struct MenuKit {
    pub art: HudArt,
    pub desk: Desk,
    pub clipboard: Box<dyn Clipboard>,
    /// Since the last frame.
    pub said: Vec<HudSound>,
    writing: Typing,
    to_end: bool,
    touches: HashMap<Id, Touch>,
    glides: HashMap<Id, (f32, u64)>,
    touch: Touch,
    said_hover: f64,
    pub(super) list_since: f64,
    body: Body,
    picked: Option<usize>,
    pub(super) arrived: f32,
    faded: f32,
    parts: Vec<Part>,

    side: f32,
    pub(super) dim: f32,
    pub(super) left: f32,
    pub(super) wide: f32,
    pub(super) y: f32,
    list_top: f32,
    list_tall: f32,
    scrolled: f32,
    area: (At, At),
    area_id: Id,
    area_name: String,
    dragged: (Id, f32),
    pub(super) slim: bool,
    pub(super) hue: f32,
    pub(super) is_inside: bool,
    pub(super) settled: bool,
    pub(super) has_moved: bool,
    pub(super) typed: Id,
    pub(super) opens: bool,
    pub(super) asked: String,
    pub(super) written: String,
    bubbles: Vec<String>,
}

impl MenuKit {
    pub fn new(art: HudArt, clipboard: Box<dyn Clipboard>) -> Self {
        Self {
            art,
            desk: Desk::default(),
            clipboard,
            said: Vec::new(),
            writing: Typing::default(),
            to_end: false,
            touches: HashMap::new(),
            glides: HashMap::new(),
            touch: Touch::default(),
            said_hover: 0.0,
            list_since: 0.0,
            body: Body::default(),
            picked: None,
            arrived: 1.0,
            faded: 1.0,
            parts: Vec::new(),
            side: SIDE_TOP,
            dim: 1.0,
            left: 0.0,
            wide: 0.0,
            y: 0.0,
            list_top: 0.0,
            list_tall: 0.0,
            scrolled: 0.0,
            area: ([0.0; 2], [0.0; 2]),
            area_id: 0,
            area_name: String::new(),
            dragged: (0, -1.0),
            slim: false,
            hue: 0.0,
            is_inside: false,
            settled: false,
            has_moved: false,
            typed: 0,
            opens: false,
            asked: String::new(),
            written: String::new(),
            bubbles: Vec::new(),
        }
    }

    /// Swaps the list everything is drawn in with the one of the window in use.
    fn swap(&mut self, window: Option<usize>) {
        if let Some(k) = window {
            let w = &mut self.desk.windows[k];
            std::mem::swap(&mut self.art.list, &mut w.list);
        }
    }

    fn enters(&mut self, before: Option<usize>) {
        let now = self.desk.window();
        self.swap(before);
        self.swap(now);
        if now.is_some() {
            let c = self.desk.clip();
            self.art.list.push_clip([c[0], c[1]], [c[2], c[3]], false);
        }
    }

    fn leaves(&mut self) {
        self.art.list.pop_clip();
        let before = self.desk.window();
        self.desk.end_window();
        let now = self.desk.window();
        self.swap(before);
        self.swap(now);
    }

    /// `veil`: how much of the match it hides, from 0 to 1.
    pub fn begin(&mut self, name: &str, veil: f32) {
        self.art.begin(self.desk.screen);
        self.desk.begin_screen(name, &self.art.list);
        self.enters(None);
        let all = [self.width(), 1080.0];
        self.art.rect([0.0; 2], all, ink(veil));
        self.side = SIDE_TOP;
        self.dim = 1.0;
        self.is_inside = false;
        self.settled = false;
    }

    pub fn width(&self) -> f32 {
        self.art.width()
    }

    pub fn center(&self) -> f32 {
        self.art.width() / 2.0
    }

    /// In pixels.
    pub fn pixels(&self, p: At) -> At {
        p.map(|v| v * self.art.unit())
    }

    fn has_side(&self) -> bool {
        self.side > SIDE_TOP
    }

    fn is_roomy(&self) -> bool {
        self.width() >= ROOMY
    }

    /// Of the pages.
    fn bar(&self) -> f32 {
        if self.is_roomy() { BAR } else { SMALL_BAR }
    }

    /// Where a page begins, right of the bar, and where it ends.
    pub fn page_left(&self) -> f32 {
        self.bar() + if self.is_roomy() { IN } else { IN / 2.0 }
    }

    pub fn page_right(&self) -> f32 {
        self.width() - if self.is_roomy() { EDGE } else { IN / 2.0 }
    }

    /// Beside the column of buttons.
    pub fn beside(&self) -> f32 {
        self.page_left() + SIDE_WIDE + 36.0
    }

    pub fn list_wide(&self) -> f32 {
        if self.has_side() {
            self.page_right() - self.beside()
        } else {
            (self.page_right() - self.page_left()).min(1240.0)
        }
    }

    pub fn list_left(&self) -> f32 {
        if self.has_side() {
            self.beside()
        } else {
            self.page_left()
        }
    }

    /// What is drawn from here to the end arrives: it fades in, and may grow, each time the menu opens or the key changes. `leaves`: how
    /// much of it is already gone. `keeps_subtabs`: they, and what comes before them, stay as they are.
    pub fn body(&mut self, key: &str, grows: bool, leaves: f32, keeps_subtabs: bool) {
        let (frame, now) = (self.desk.frame, self.desk.time);
        let b = &mut self.body;
        if key != b.key || frame > b.frame + 1 {
            b.since = now;
        }
        key.clone_into(&mut b.key);
        b.frame = frame;
        (b.grows, b.leaves, b.keeps_subtabs) = (grows, leaves, keeps_subtabs);
        self.picked = None;
        // the buy menu takes the time it takes in the game
        let lasts = if grows { 0.167 } else { 0.14 };
        let left = 1.0 - ((now - b.since) as f32 / lasts).clamp(0.0, 1.0);
        self.arrived = 1.0 - left * left;
        self.parts.clear();
        self.add_part();
    }

    fn add_part(&mut self) {
        if let Some(window) = self.desk.window() {
            let from = self.art.list.corner_count();
            self.parts.push(Part { window, from });
        }
    }

    /// How much of the body is seen, in this frame.
    pub fn fade(&mut self, part: f32) {
        self.faded = part;
    }

    /// How much of it already arrived, from 0 to 1.
    pub fn has_arrived(&self) -> f32 {
        self.arrived
    }

    pub fn end(&mut self) {
        let seen = self.arrived * self.faded * (1.0 - self.body.leaves);
        if (self.arrived < 1.0 || self.faded < 1.0 || self.body.leaves > 0.0)
            && self.body.frame == self.desk.frame
        {
            let u = self.art.unit();
            let size = 0.95 + 0.05 * self.arrived;
            let middle = [self.center() * u, 540.0 * u];
            let grows = self.body.grows;
            let now = self.desk.window();
            for p in &self.parts {
                let list = if Some(p.window) == now {
                    &mut self.art.list
                } else {
                    &mut self.desk.windows[p.window].list
                };
                list.arrive(p.from, seen, |v| {
                    if !grows {
                        return v;
                    }
                    [0, 1].map(|k| middle[k] + (v[k] - middle[k]) * size)
                });
            }
        }
        self.parts.clear();
        self.faded = 1.0;
        for t in std::mem::take(&mut self.bubbles) {
            self.draw_bubble(&t);
        }
        self.leaves();
    }

    pub(super) fn say(&mut self, what: HudSound) {
        self.said.push(what);
    }

    /// Follows the target; the first time, it is already there.
    pub fn glide(&mut self, name: &str, target: f32, rate: f32) -> f32 {
        let (id, frame, dt) = (self.desk.id(name), self.desk.frame, self.desk.dt);
        let (now, last) = self.glides.entry(id).or_default();
        if frame > *last + 1 {
            *now = target;
        }
        *last = frame;
        *now += (target - *now) * (1.0 - (-rate * dt).exp());
        if (target - *now).abs() < 0.002 {
            *now = target;
        }
        *now
    }

    /// A place that answers to the mouse, with the usual sounds. True: it was clicked.
    pub fn zone(&mut self, name: &str, at: At, size: At) -> bool {
        let (hover, press) = (HudSound::MenuHover, HudSound::MenuClick);
        self.zone_with(name, at, size, Some(hover), Some(press))
    }

    pub fn zone_with(
        &mut self,
        name: &str,
        at: At,
        size: At,
        hover: Option<HudSound>,
        press: Option<HudSound>,
    ) -> bool {
        let p = self.pixels(at);
        let s = self.pixels(size).map(|v| v.max(1.0));
        let id = self.desk.id(name);
        let d = &mut self.desk;
        let clicked = d.press(id, [p[0], p[1], p[0] + s[0], p[1] + s[1]]);
        let (over, holds, taken) = (d.is_over(), d.is_held(), d.is_taken());
        let mut t = self.touches.get(&id).copied().unwrap_or_default();
        if d.frame > t.frame + 1 {
            t = Touch::default();
        }
        t.frame = d.frame;
        // what a list brings under a still mouse makes no sound, nor what is crossed in a rush
        let (now, dt, moves) = (d.time, d.dt, d.moved != [0.0; 2]);
        if let Some(h) = hover.filter(|_| over && !t.is_over && moves)
            && now - self.said_hover > 0.035
        {
            self.said_hover = now;
            self.say(h);
        }
        // when it goes down: it answers at once
        if let Some(c) = press.filter(|_| taken) {
            self.say(c);
        }
        t.is_over = over;
        let follow = |v: &mut f32, on: bool, rate: f32| {
            *v += (f32::from(u8::from(on)) - *v) * (1.0 - (-rate * dt).exp());
        };
        follow(&mut t.over, over, if over { 28.0 } else { 12.0 });
        follow(&mut t.held, holds && over, if holds { 45.0 } else { 16.0 });
        self.touch = t;
        self.touches.insert(id, t);
        clicked
    }

    /// The mouse is on the last zone.
    pub fn over(&self) -> bool {
        self.touch.is_over
    }

    /// Of the last zone, from 0 to 1: how much the mouse has been over it.
    pub fn warm(&self) -> f32 {
        self.touch.over
    }

    pub fn held(&self) -> f32 {
        self.touch.held
    }

    pub fn warm_between(&self, cold: f32, hot: f32) -> f32 {
        cold + (hot - cold) * self.touch.over
    }

    /// A thin round line inside of it.
    pub fn border(&mut self, at: At, size: At, c: HudColor) {
        let round = SOFT.min(size[1] * 0.3);
        self.art.ring(at, size, round, c, 1.2);
    }

    /// Of the last zone.
    pub fn card_edge(&mut self, at: At, size: At) {
        let w = self.warm();
        self.art
            .ring(at, size, ROUND, bone(0.08 + 0.42 * w), 1.0 + w);
    }

    /// `corners`: from the top left, clockwise.
    pub fn skewed(
        &mut self,
        (left, right): (f32, f32),
        (top, bottom): (f32, f32),
        lean: f32,
        corners: [HudColor; 4],
    ) {
        let p = [
            [left + lean, top],
            [right + lean, top],
            [right, bottom],
            [left, bottom],
        ];
        let p = p.map(|q| self.pixels(q));
        self.art.list.blend(p, corners.map(HudColor::packed));
    }

    /// A rectangle with a color on top and another one below.
    pub fn shaded(&mut self, at: At, size: At, top: HudColor, low: HudColor) {
        let (x, y) = ((at[0], at[0] + size[0]), (at[1], at[1] + size[1]));
        self.skewed(x, y, 0.0, [top, top, low, low]);
    }

    pub fn measure_text(&self, face: Face, points: f32, text: &str) -> At {
        self.art.measure(face, points, text, 0.0)
    }

    pub fn text_wide(&self, face: Face, points: f32, text: &str) -> f32 {
        self.measure_text(face, points, text)[0]
    }

    pub fn middle(&mut self, face: Face, points: f32, center: At, text: &str, color: HudColor) {
        self.art.centered(face, points, center, text, color);
    }

    /// Its height.
    pub fn paragraph(
        &mut self,
        face: Face,
        points: f32,
        at: At,
        wide: f32,
        text: &str,
        color: HudColor,
    ) -> f32 {
        let u = self.art.unit();
        let size = self.art.letter_height(face, points) * u;
        let font = self.art.font(face);
        let p = self.pixels(at);
        let list = &mut self.art.list;
        let text = list.fonts.wrap(font, size, text, wide * u);
        list.text(font, size, p, color.packed(), &text);
        list.fonts.measure(font, size, &text)[1] / u
    }

    pub fn shortened(&self, face: Face, points: f32, text: &str, wide: f32) -> String {
        if self.text_wide(face, points, text) <= wide {
            return text.into();
        }
        let mut t = text.to_string();
        loop {
            t.pop();
            let shown = format!("{t}...");
            if t.is_empty() || self.text_wide(face, points, &shown) <= wide {
                return shown;
            }
        }
    }

    /// As big as it goes without stretching.
    pub fn fit(&mut self, g: Option<&HudImage>, at: At, size: At, tint: HudColor) {
        let Some(i) = g.filter(|g| g.w > 0.0 && g.h > 0.0) else {
            return;
        };
        let k = (size[0] / i.w).min(size[1] / i.h);
        let (w, h) = (i.w * k, i.h * k);
        let p = [at[0] + (size[0] - w) / 2.0, at[1] + (size[1] - h) / 2.0];
        self.art.picture(g, p, [w, h], tint, (false, false));
    }

    /// The bar of pages: what is played, the pages with their signs, and at its foot the way back to the game. True when another page was
    /// chosen.
    pub fn bar_of_pages(
        &mut self,
        over: &str,
        title: &str,
        names: &[(&str, &str)],
        page: &mut usize,
    ) -> bool {
        const TALL: f32 = 50.0;
        const PITCH: f32 = 56.0;
        const FROM: f32 = 138.0;
        let (wide, roomy) = (self.bar(), self.is_roomy());
        self.art.rect([0.0; 2], [wide, 1080.0], ink(0.62));
        self.art.rect([wide - 1.0, 0.0], [1.0, 1080.0], bone(0.07));
        if roomy {
            let title = self.shortened(Face::Title, 19.0, title, wide - 48.0);
            self.art
                .line(Face::Medium, 10.0, 26.0, 50.0, over, bone(0.5));
            self.art
                .line(Face::Title, 19.0, 26.0, 78.0, &title, bone(1.0));
        }
        let goal = FROM + PITCH * *page as f32;
        let y = self.glide("mark", goal, 22.0);
        let (x, size) = (12.0, [wide - 24.0, TALL]);
        self.art.soft_panel([x, y], size, SOFT + 2.0, bone(0.96));
        let mut changed = false;
        for (k, (name, sign)) in names.iter().enumerate() {
            let at = [x, FROM + PITCH * k as f32];
            if self.zone(name, at, size) && k != *page {
                *page = k;
                changed = true;
            }
            let w = self.warm();
            if !roomy {
                self.tip(name);
            }
            // the letters turn dark as the mark comes under them
            let under = 1.0 - ((y - at[1]).abs() / TALL).min(1.0);
            if w > 0.01 {
                (self.art).soft_panel(at, size, SOFT + 2.0, bone(0.08 * w * (1.0 - under)));
            }
            let c = blend(bone(0.66 + 0.34 * w), ink(1.0), under);
            let middle = at[1] + TALL / 2.0;
            let left = if roomy { x + 16.0 } else { wide / 2.0 - 11.0 };
            (self.art).image(sign, [left, middle - 11.0], [22.0, 22.0], c);
            if roomy {
                self.art.line(Face::Medium, 12.5, x + 50.0, middle, name, c);
            }
        }
        changed
    }

    /// The lowest buttons of the bar, from the bottom: the first is the one that matters.
    pub fn foot(&mut self, n: usize, text: &str, sign: &str, main: bool) -> bool {
        const TALL: f32 = 50.0;
        let at = [12.0, 1080.0 - 20.0 - (n + 1) as f32 * (TALL + 8.0) + 8.0];
        let size = [self.bar() - 24.0, TALL];
        let pressed = self.zone(text, at, size);
        let (w, held, roomy) = (self.warm(), self.held(), self.is_roomy());
        if !roomy {
            self.tip(text);
        }
        let (fill, c) = if main {
            (blend(accent(1.0), bone(1.0), 0.25 * w), ink(1.0))
        } else {
            (bone(0.06 + 0.08 * w), bone(0.75 + 0.25 * w))
        };
        let sinks = 2.0 * held;
        let (at, size) = (at.map(|v| v + sinks), size.map(|v| v - 2.0 * sinks));
        self.art.soft_panel(at, size, SOFT + 2.0, fill);
        let middle = at[1] + size[1] / 2.0;
        let left = if roomy { 28.0 } else { self.bar() / 2.0 - 11.0 };
        (self.art).image(sign, [left, middle - 11.0], [22.0, 22.0], c);
        if roomy {
            self.art.line(Face::Bold, 12.0, 62.0, middle, text, c);
        }
        pressed
    }

    /// The name of the page, large. With `back`, an arrow before it: true when that was pressed.
    pub fn page_title(&mut self, text: &str, back: bool) -> bool {
        const Y: f32 = 72.0;
        let mut x = self.page_left();
        let mut pressed = false;
        if back {
            pressed = self.zone("back", [x, Y - 24.0], [48.0, 48.0]);
            let (w, c) = (self.warm(), [x + 24.0, Y]);
            self.art.disc(c, 24.0, bone(0.1 + 0.12 * w));
            let thick = 2.6 * self.art.unit();
            let by = -2.0 * w;
            let head = [[4.0, -8.0], [-4.0, 0.0], [4.0, 8.0]];
            let head = head.map(|p| self.pixels([c[0] + p[0] + by - 1.0, c[1] + p[1]]));
            self.art.list.polyline(&head, bone(1.0).packed(), thick);
            x += 64.0;
        }
        self.art.line(Face::Title, 31.0, x, Y, text, bone(1.0));
        pressed
    }

    /// The ones inside a page. The one clicked is in `picked` and is for the next frame: this one still draws the page it started. What a
    /// page draws before them stays still when another one is chosen.
    pub fn subtabs(&mut self, names: &[&str], current: usize) {
        const POINTS: f32 = 12.0;
        const PAD: f32 = 20.0;
        const Y: f32 = 112.0;
        const TALL: f32 = 44.0;
        let names: Vec<String> = names.iter().map(|n| plain(n)).collect();
        let wide: Vec<f32> = names
            .iter()
            .map(|n| self.text_wide(Face::Medium, POINTS, n) + 2.0 * PAD)
            .collect();
        let from = self.page_left();
        let all = wide.iter().sum::<f32>();
        self.art
            .panel([from, Y], [all + 8.0, TALL], TALL / 2.0, bone(0.08));
        let start = from + 4.0 + wide.iter().take(current).sum::<f32>();
        let mark = self.glide("submark", start, 22.0);
        let size = self.glide("submark size", wide[current.min(wide.len() - 1)], 22.0);
        (self.art).soft_panel(
            [mark, Y + 4.0],
            [size, TALL - 8.0],
            TALL / 2.0 - 4.0,
            bone(0.96),
        );
        let mut x = from + 4.0;
        for (k, n) in names.iter().enumerate() {
            let w = wide[k];
            let (hover, press) = (HudSound::SubtabHover, HudSound::MenuClick);
            let id = format!("sub{n}");
            if self.zone_with(&id, [x, Y], [w, TALL], Some(hover), Some(press)) && k != current {
                self.picked = Some(k);
            }
            let under = 1.0 - ((mark - x).abs() / w).min(1.0);
            let c = blend(bone(self.warm_between(0.66, 1.0)), ink(1.0), under);
            let middle = [x + w / 2.0, Y + TALL / 2.0];
            self.middle(Face::Medium, POINTS, middle, n, c);
            x += w;
        }
        if self.body.keeps_subtabs
            && let Some(p) = self.parts.first_mut()
        {
            p.from = self.art.list.corner_count();
        }
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    pub fn button(&mut self, text: &str, at: At, size: At) -> bool {
        self.button_with(text, at, size, Look::Plain, true, HudSound::MenuClick)
    }

    /// What is after "##" in the text only tells it from others.
    pub fn button_with(
        &mut self,
        text: &str,
        at: At,
        size: At,
        look: Look,
        on: bool,
        press: HudSound,
    ) -> bool {
        self.desk.off += u32::from(!on);
        let clicked = self.zone_with(text, at, size, Some(HudSound::MenuHover), Some(press));
        self.desk.off -= u32::from(!on);
        let dim = if on { self.dim } else { self.dim * 0.4 };
        let held = self.held();
        let (sinks, w) = (3.0 * held, if on { self.warm() } else { 0.0 });
        // it sinks under the mouse
        let at = at.map(|v| v + sinks);
        let size = size.map(|v| v - 2.0 * sinks);
        let round = SOFT.min(size[1] * 0.3);
        let fill = match look {
            Look::Plain => bone(0.1 + 0.1 * w + 0.08 * held),
            Look::Main => blend(accent(1.0), bone(1.0), 0.25 * w),
            Look::Done => bone(0.05),
        };
        self.art.soft_panel(at, size, round, fill.faded(dim));
        let mut points = (size[1] * 0.26).clamp(10.5, 13.0);
        let label = &*plain(text.split("##").next().unwrap_or(text));
        let wide = self.text_wide(Face::Medium, points, label);
        if wide > size[0] - 20.0 {
            points *= (size[0] - 20.0) / wide;
        }
        let c = match look {
            Look::Plain => bone(1.0),
            Look::Main => ink(1.0),
            Look::Done => bone(0.55),
        };
        let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        self.middle(Face::Medium, points, middle, label, c.faded(dim));
        clicked
    }

    /// The column on the left: big buttons, one under the other.
    pub fn side(&mut self, text: &str) -> bool {
        self.side_with(text, Look::Plain, true)
    }

    pub fn side_with(&mut self, text: &str, look: Look, on: bool) -> bool {
        let at = [self.page_left(), self.side];
        self.side += 60.0;
        self.button_with(text, at, [SIDE_WIDE, 52.0], look, on, HudSound::MenuClick)
    }

    pub fn side_title(&mut self, over: &str, big: &str) {
        const TALL: f32 = 88.0;
        let (at, size) = ([self.page_left(), self.side], [SIDE_WIDE, TALL]);
        self.art.panel(at, size, ROUND, bone(0.07));
        let (x, y) = (at[0] + 22.0, self.side);
        self.art
            .line(Face::Medium, 10.0, x, y + 28.0, &plain(over), bone(0.5));
        let big = self.shortened(Face::Title, 19.0, big, SIDE_WIDE - 44.0);
        self.art
            .line(Face::Title, 19.0, x, y + 57.0, &big, bone(1.0));
        self.side += TALL + 12.0;
    }

    pub fn side_text(&mut self, text: &str) {
        let at = [self.page_left() + 4.0, self.side + 4.0];
        let wide = SIDE_WIDE - 8.0;
        self.side += self.paragraph(Face::Regular, 11.0, at, wide, text, bone(0.6)) + 18.0;
    }

    pub fn side_search(&mut self, text: &mut String, most: usize) {
        let (at, size) = ([self.page_left(), self.side], [SIDE_WIDE, 50.0]);
        self.typing(text, most, "Search", (at, size), 12.0, true);
        self.side += 62.0;
    }

    pub fn side_gap(&mut self, units: f32) {
        self.side += units;
    }

    /// Where the next thing of the column goes.
    pub fn side_y(&self) -> f32 {
        self.side
    }

    /// A text that is written over the field of the menu. `takes_keys`: writing starts it without a click. `most`: bytes, with the one
    /// that ends it.
    pub fn typing(
        &mut self,
        text: &mut String,
        most: usize,
        empty: &str,
        (at, size): (At, At),
        points: f32,
        takes_keys: bool,
    ) -> bool {
        let looks = takes_keys;
        self.field(at, size, false, false);
        let u = self.art.unit();
        if looks {
            let c = bone(1.0).packed();
            let y = at[1] + size[1] / 2.0;
            let ring = self.pixels([at[0] + 23.0, y - 2.0]);
            self.art.list.circle(ring, 7.0 * u, c, 0, 2.0 * u);
            let p = self.pixels([at[0] + 28.0, y + 3.0]);
            let q = self.pixels([at[0] + 33.0, y + 9.0]);
            self.art.list.line(p, q, c, 2.4 * u);
        }
        self.desk.push(empty);
        let id = self.desk.id("##text");
        self.desk.pop();
        let d = &mut self.desk;
        if takes_keys
            && !d.typing()
            && !d.holds_any()
            && !d.key(super::desk::key::CONTROL)
            && !d.any_popup()
        {
            let mut came = false;
            for c in d.text.chars() {
                let v = c as u32;
                if (32..0x800).contains(&v) && v != 127 && text.len() + 3 < most {
                    text.push(c);
                    came = true;
                }
            }
            if came {
                d.wants = id;
                self.to_end = true;
            }
        }
        let size_of = (self.art.letter_height(Face::Regular, points) * u + 0.5).floor();
        let inside = if looks { 45.0 } else { 10.0 };
        let p = self.pixels([at[0] + inside, at[1]]);
        let pad = ((size[1] * u - size_of) / 2.0).max(0.0);
        let wide = (size[0] - inside - 8.0) * u;
        let look = Field {
            font: self.art.font(Face::Regular),
            size: size_of,
            place: [p[0], p[1], p[0] + wide, p[1] + size_of + 2.0 * pad],
            inside: [0.0, pad],
            hint: empty,
            most,
            number: false,
            selects_all: false,
            to_end: self.to_end,
        };
        let changed = self.write_in(id, text, &look);
        if self.desk.is_held() {
            self.to_end = false;
        }
        self.settled = self.desk.is_let_go_changed();
        if self.desk.is_held() {
            self.border(at, size, bone(0.7));
        }
        changed
    }

    pub(super) fn write_in(&mut self, id: Id, text: &mut String, look: &Field) -> bool {
        let list = &mut self.art.list;
        (self.writing).show(&mut self.desk, &mut *self.clipboard, list, id, text, look)
    }

    /// A part that scrolls; what is in it is placed from `area_top`.
    pub fn begin_area(&mut self, name: &str, at: At, size: At) {
        self.area = (at, size);
        (self.list_top, self.list_tall) = (at[1], size[1]);
        self.area_id = self.desk.id(name);
        name.clone_into(&mut self.area_name);
        let u = self.art.unit();
        if self.dragged.0 == self.area_id && self.dragged.1 >= 0.0 {
            self.desk.scroll_part(name, self.dragged.1 * u);
        }
        let before = self.desk.window();
        let (p, s) = (self.pixels(at), self.pixels(size));
        self.desk.begin_part(name, p, s, &self.art.list);
        self.enters(before);
        self.scrolled = self.desk.scrolled() / u;
        if !self.parts.is_empty() {
            self.add_part();
        }
    }

    pub fn area_top(&self) -> f32 {
        self.list_top - self.scrolled
    }

    pub fn shows(&self, y: f32, tall: f32) -> bool {
        y + tall > self.list_top && y < self.list_top + self.list_tall
    }

    /// `tall`: of everything that was placed in it.
    pub fn end_area(&mut self, tall: f32) {
        let u = self.art.unit();
        self.desk.content(tall * u);
        self.leaves();
        let (at, size) = self.area;
        let most = tall - size[1];
        if most <= 1.0 {
            return;
        }
        // the bar on the right, which can be dragged
        const WIDE: f32 = 5.0;
        let x = at[0] + size[0] + 6.0;
        let thumb = (size[1] * size[1] / tall).max(30.0);
        let room = size[1] - thumb;
        self.desk.push_number(self.area_id);
        self.zone_with("bar", [x - 5.0, at[1]], [WIDE + 10.0, size[1]], None, None);
        let (over, holds) = (self.over(), self.desk.is_held());
        self.desk.pop();
        if holds {
            let part = (self.desk.mouse[1] / u - at[1] - thumb / 2.0) / room;
            self.dragged = (self.area_id, part.clamp(0.0, 1.0) * most);
        } else if self.dragged.0 == self.area_id {
            self.dragged = (0, -1.0);
        }
        (self.art).panel([x, at[1]], [WIDE, size[1]], WIDE / 2.0, bone(0.07));
        let y = at[1] + room * (self.scrolled / most).clamp(0.0, 1.0);
        let lit = if over || holds { 0.8 } else { 0.35 };
        (self.art).soft_panel([x, y], [WIDE, thumb], WIDE / 2.0, bone(lit));
    }

    /// Of the last zone, when the mouse rests on it.
    pub fn tip(&mut self, text: &str) {
        if self.desk.rests() {
            self.bubble(text);
        }
    }

    /// Next to the mouse, over everything.
    pub fn bubble(&mut self, text: &str) {
        self.bubbles.push(text.into());
    }

    fn draw_bubble(&mut self, text: &str) {
        const MOST: f32 = 420.0;
        const POINTS: f32 = 11.0;
        let u = self.art.unit();
        let size = self.art.letter_height(Face::Regular, POINTS) * u;
        let font = self.art.font(Face::Regular);
        let fonts = &self.art.list.fonts;
        let shown = fonts.wrap(font, size, text, MOST * u);
        let t = fonts.measure(font, size, &shown);
        let mouse = self.desk.mouse.map(|v| v / u);
        let room = [t[0] / u + 26.0, t[1] / u + 20.0];
        let under = mouse[1] + 22.0;
        let at = [
            (mouse[0] + 14.0).clamp(6.0, (self.width() - room[0] - 6.0).max(6.0)),
            if under + room[1] > 1074.0 {
                mouse[1] - room[1] - 10.0
            } else {
                under
            },
        ];
        let before = self.desk.window();
        self.desk.begin_over(&self.art.list);
        self.enters(before);
        self.art.soft_panel(at, room, SOFT, bone(0.98));
        let words = [at[0] + 13.0, at[1] + 10.0];
        self.paragraph(Face::Regular, POINTS, words, MOST, text, ink(1.0));
        self.leaves();
    }

    /// A button that stays lit.
    pub fn lit(&mut self, text: &str, at: At, size: At, on: bool) -> bool {
        let (hover, press) = (HudSound::SubtabHover, HudSound::MenuClick);
        let clicked = self.zone_with(text, at, size, Some(hover), Some(press));
        let w = self.warm();
        let (fill, words) = if on {
            (bone(0.96), ink(1.0))
        } else {
            (bone(0.07 + 0.09 * w), bone(0.7 + 0.3 * w))
        };
        self.art.soft_panel(at, size, SOFT.min(size[1] * 0.3), fill);
        let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        self.middle(Face::Medium, 10.5, middle, &plain(text), words);
        clicked
    }

    pub(super) fn open_popup(&mut self, name: &str, asks: bool) {
        self.desk.open_popup(name, asks);
        self.list_since = self.desk.time;
    }

    /// False: it is not open.
    pub(super) fn begin_popup(&mut self, name: &str, at: At, size: At) -> bool {
        let (p, s) = (self.pixels(at), self.pixels(size));
        let before = self.desk.window();
        if !self.desk.begin_popup(name, p, s, &self.art.list) {
            return false;
        }
        self.enters(before);
        true
    }

    /// `part`: how much of it is there; it unrolls from that line, in pixels.
    pub(super) fn end_popup(&mut self, part: f32, from: Option<f32>) {
        if part < 1.0 {
            self.art.list.arrive(0, part, |v| match from {
                Some(y) => [v[0], y + (v[1] - y) * (0.6 + 0.4 * part)],
                None => v,
            });
        }
        self.leaves();
    }

    /// What was drawn in this frame, from the back to the front.
    pub fn lists(&self) -> Vec<&crate::ui::list::List> {
        let order = self.desk.order();
        order.iter().map(|k| &self.desk.windows[*k].list).collect()
    }

    /// Opens the question with that name, from anywhere.
    pub fn ask(&mut self, name: &str) {
        name.clone_into(&mut self.asked);
    }

    /// A question over everything. It has to be put in every frame, and says when the answer is yes.
    pub fn confirm(
        &mut self,
        name: &str,
        title: &str,
        text: &str,
        yes: &str,
        check: Option<(&str, &mut bool)>,
    ) -> bool {
        if self.asked == name {
            self.asked.clear();
            self.open_popup(name, true);
            self.say(HudSound::PanelOpen);
        }
        let all = [self.width(), 1080.0];
        if !self.begin_popup(name, [0.0; 2], all) {
            return false;
        }
        let (wide, y) = (640.0, 380.0);
        let x = self.center() - wide / 2.0;
        let tall = if check.is_some() { 300.0 } else { 260.0 };
        self.art.rect([0.0; 2], all, color(0.0, 0.0, 0.0, 0.62));
        let c = self.center();
        self.art
            .panel([x, y], [wide, tall], 22.0, hex(0x1E_1B19, 0.99));
        (self.art).line(
            Face::Title,
            19.0,
            x + 40.0,
            y + 46.0,
            &plain(title),
            bone(1.0),
        );
        let at = [x + 40.0, y + 78.0];
        self.paragraph(Face::Regular, 11.0, at, wide - 80.0, text, bone(0.8));
        if let Some((name, on)) = check {
            let at = [x + 40.0, y + tall - 130.0];
            if self.zone("check", at, [wide - 80.0, 28.0]) {
                *on = !*on;
            }
            let fill = if *on { accent(1.0) } else { bone(0.16) };
            (self.art).panel([at[0], at[1] + 4.0], [20.0, 20.0], 6.0, fill);
            let words = [at[0] + 32.0, at[1] + 4.0];
            self.art.text(Face::Regular, 11.0, words, name, bone(1.0));
        }
        let (low, size) = (y + tall - 76.0, [220.0, 52.0]);
        let click = HudSound::MenuClick;
        let said = self.button_with(yes, [c + 60.0, low], size, Look::Main, true, click);
        let close = HudSound::PanelClose;
        let no = self.button_with("CANCEL", [c - 170.0, low], size, Look::Plain, true, close);
        if no || said || self.desk.key_again(super::desk::key::ESCAPE) {
            self.desk.close_popup();
        }
        let t = ((self.desk.time - self.list_since) as f32 / 0.15).clamp(0.0, 1.0);
        self.end_popup(t, None);
        said
    }

    pub fn cursor(&self) -> Cursor {
        self.desk.cursor
    }

    /// Forgets what was not touched for a while.
    pub fn tidy(&mut self) {
        let old = self.desk.frame.saturating_sub(600);
        if self.desk.frame.is_multiple_of(600) {
            self.touches.retain(|_, t| t.frame > old);
            self.glides.retain(|_, g| g.1 > old);
        }
    }
}

/// The color of a hue, as the screen takes it.
pub(super) fn of_hue(h: f32, s: f32, v: f32) -> [f32; 3] {
    if s == 0.0 {
        return [v; 3];
    }
    let h = (h % 1.0) / (60.0 / 360.0);
    let i = h as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// Hue, how much color it has and how light it is.
pub(super) fn hue_of([mut r, mut g, mut b]: [f32; 3]) -> [f32; 3] {
    let mut k = 0.0;
    if g < b {
        std::mem::swap(&mut g, &mut b);
        k = -1.0;
    }
    if r < g {
        std::mem::swap(&mut r, &mut g);
        k = -2.0 / 6.0 - k;
    }
    let chroma = r - g.min(b);
    [
        (k + (g - b) / (6.0 * chroma + 1e-20)).abs(),
        chroma / (r + 1e-20),
        r,
    ]
}

pub(super) fn packed(c: [f32; 3]) -> u32 {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    rgba(r, g, b, 255)
}

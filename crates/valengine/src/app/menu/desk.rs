//! Where the mouse is and what it holds: what Dear ImGui does for the menus of the original, with the same rules about which button
//! answers, which window is over the others and when a list closes. It draws nothing.
use crate::app::input::Input;
use crate::ui::list::{At, List};
use std::collections::HashMap;

/// A button, a list or anything else that lasts from one frame to the next. 0: nothing.
pub type Id = u64;
/// Held when the mouse went down where there is nothing.
const NOTHING: Id = 1;

const REPEAT_AFTER: f32 = 0.275;
const REPEAT_EACH: f32 = 0.05;
/// How long the mouse has to rest on something before its explanation comes.
const TIP_AFTER: f32 = 0.15;

pub mod key {
    pub const BACK: usize = 0x08;
    pub const ENTER: usize = 0x0D;
    pub const SHIFT: usize = 0x10;
    pub const CONTROL: usize = 0x11;
    pub const ALT: usize = 0x12;
    pub const ESCAPE: usize = 0x1B;
    pub const END: usize = 0x23;
    pub const HOME: usize = 0x24;
    pub const LEFT: usize = 0x25;
    pub const RIGHT: usize = 0x27;
    pub const INSERT: usize = 0x2D;
    pub const DELETE: usize = 0x2E;
    pub const SPACE: usize = 0x20;
    pub const COMMA: usize = 0xBC;
    pub const PERIOD: usize = 0xBE;
}

/// Left, top, right and bottom, in pixels.
pub type Rect = [f32; 4];

pub fn has(r: Rect, p: At) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[2] && p[1] < r[3]
}

fn meets(a: Rect, b: Rect) -> bool {
    a[1] < b[3] && a[3] > b[1] && a[0] < b[2] && a[2] > b[0]
}

fn both(a: Rect, b: Rect) -> Rect {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn mixed(seed: Id, bytes: &[u8]) -> Id {
    let mut h = seed ^ 0xCBF2_9CE4_8422_2325;
    for b in bytes {
        h = (h ^ Id::from(*b)).wrapping_mul(0x0100_0000_01B3);
    }
    // the first ones have a meaning
    h | 1 << 63
}

/// How many times something held for `to` seconds repeats since it was held for `from`.
fn repeats(from: f32, to: f32) -> bool {
    if to == 0.0 {
        return true;
    }
    if from >= to {
        return false;
    }
    let count = |t: f32| {
        if t < REPEAT_AFTER {
            -1
        } else {
            ((t - REPEAT_AFTER) / REPEAT_EACH) as i32
        }
    };
    count(to) > count(from)
}

pub(super) struct Window {
    id: Id,
    /// The one it is in.
    inside: Option<usize>,
    root: usize,
    rect: Rect,
    clip: Rect,
    scrolls: bool,
    pub list: List,
}

/// Of a window in the last frame, for knowing where the mouse is before this one is drawn.
struct Seen {
    id: Id,
    root: Id,
    inside: Option<usize>,
    rect: Rect,
    scrolls: bool,
}

#[derive(Default)]
struct Scroll {
    now: f32,
    most: f32,
    /// Of what is in it.
    tall: f32,
    wanted: Option<f32>,
}

struct Popup {
    id: Id,
    opened: u64,
    drawn: u64,
    /// Everything else waits until it is answered.
    asks: bool,
}

/// The last thing that was put.
#[derive(Clone, Copy, Default)]
struct Item {
    id: Id,
    /// The mouse is in its rectangle.
    under: bool,
    off: bool,
}

/// Something that was let go.
#[derive(Clone, Copy, Default)]
struct Gone {
    id: Id,
    until: u64,
    edited: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Text,
    Turn,
    /// Something moves to the left and to the right.
    Sides,
}

pub struct Desk {
    pub frame: u64,
    pub time: f64,
    pub dt: f32,
    pub screen: At,
    pub mouse: At,
    pub moved: At,
    there: bool,
    pub down: [bool; 2],
    pub clicked: [bool; 2],
    /// How far the mouse went, at most, since the left button went down.
    dragged: f32,
    held_for: [f32; 2],
    /// How tall a line of the usual letters is, for the wheel.
    pub line: f32,
    clicks: (i32, f64, At),
    pub wheel: f32,
    raw: [bool; 256],
    keys: [bool; 256],
    keys_for: [f32; 256],
    pub text: String,
    pub cursor: Cursor,

    pub(super) active: Id,
    active_before: Id,
    alive: Id,
    pub(super) fresh: bool,
    /// The one held lets others answer.
    pub(super) shares: bool,
    edited: bool,
    gone: Gone,
    hovered: Id,
    hovered_off: bool,
    tip: (Id, f32, f32),
    item: Item,

    pub(super) windows: Vec<Window>,
    spare: Vec<List>,
    seen: Vec<Seen>,
    over: Id,
    now: Vec<usize>,
    ids: Vec<Id>,
    scrolls: HashMap<Id, Scroll>,
    popups: Vec<Popup>,
    /// More than 0: nothing answers.
    pub off: u32,
    pub repeat: bool,
    /// A text is being written: this frame, and the last one.
    pub(super) writes: (bool, bool),
    /// The text that will be written in the next frame without a click.
    pub(super) wants: Id,
    pub(super) given: Id,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            frame: 1,
            time: 0.0,
            dt: 0.0,
            screen: [1920.0, 1080.0],
            mouse: [-1.0; 2],
            moved: [0.0; 2],
            there: false,
            down: [false; 2],
            clicked: [false; 2],
            dragged: 0.0,
            held_for: [-1.0; 2],
            line: 16.0,
            clicks: (0, -9.0, [0.0; 2]),
            wheel: 0.0,
            raw: [false; 256],
            keys: [false; 256],
            keys_for: [-1.0; 256],
            text: String::new(),
            cursor: Cursor::Arrow,
            active: 0,
            active_before: 0,
            alive: 0,
            fresh: false,
            shares: false,
            edited: false,
            gone: Gone::default(),
            hovered: 0,
            hovered_off: false,
            tip: (0, 0.0, 0.0),
            item: Item::default(),
            windows: Vec::new(),
            spare: Vec::new(),
            seen: Vec::new(),
            over: 0,
            now: Vec::new(),
            ids: Vec::new(),
            scrolls: HashMap::new(),
            popups: Vec::new(),
            off: 0,
            repeat: false,
            writes: (false, false),
            wants: 0,
            given: 0,
        }
    }
}

impl Desk {
    /// Once for each frame, before anything is put. `open`: the menus get what is pressed; what was held before does not count. `scale`: from the
    /// pixels of the window to those of the screen.
    pub fn begin(&mut self, input: &Input, scale: At, open: bool, screen: At, dt: f32) {
        self.frame += 1;
        self.time += f64::from(dt);
        self.dt = dt;
        self.screen = screen;
        self.cursor = Cursor::Arrow;
        self.read(input, scale, open);

        if self.active != 0 && self.alive != self.active && self.active_before == self.active {
            self.let_go();
        }
        self.active_before = self.active;
        self.alive = 0;
        self.fresh = false;
        self.hovered = 0;
        self.hovered_off = false;
        if self.active == NOTHING {
            self.alive = NOTHING;
            if !self.down[0] {
                self.let_go();
            }
        }
        self.given = std::mem::take(&mut self.wants);
        self.writes = (false, self.writes.0);

        // the windows of the last frame say what is under the mouse
        self.seen.clear();
        let mut order = Vec::new();
        for k in 0..self.windows.len() {
            if self.windows[k].inside.is_none() {
                self.branch(k, &mut order);
            }
        }
        let place = |k: usize| order.iter().position(|o| *o == k);
        for &k in &order {
            let w = &self.windows[k];
            self.seen.push(Seen {
                id: w.id,
                root: self.windows[w.root].id,
                inside: w.inside.and_then(place),
                rect: w.rect,
                scrolls: w.scrolls,
            });
        }
        for w in self.windows.drain(..) {
            let mut list = w.list;
            list.clear();
            self.spare.push(list);
        }
        let last = self.frame - 1;
        self.popups.retain(|p| p.drawn >= last || p.opened >= last);
        let under = self.seen.iter().rposition(|w| has(w.rect, self.mouse));
        let under = under.filter(|_| self.there);
        // only what asks answers
        let asks = self.popups.iter().rev().find(|p| p.asks && p.drawn == last);
        let free = under.filter(|k| asks.is_none_or(|p| self.seen[*k].root == p.id));
        self.over = free.map_or(0, |k| self.seen[k].id);
        self.scroll(free);

        let (id, timer, rest) = &mut self.tip;
        if *id != 0 {
            *timer += dt;
            *rest = 0.0;
            *id = 0;
        } else if *timer > 0.0 {
            *rest += dt;
            if *rest >= 0.25f32.max(dt * 2.0) {
                (*timer, *rest) = (0.0, 0.0);
            }
        }
    }

    fn read(&mut self, input: &Input, scale: At, open: bool) {
        let before = (self.mouse, self.there);
        if open {
            self.there = input.pointer.is_some();
            if let Some(p) = input.pointer {
                self.mouse = [0, 1].map(|k| (p[k] * scale[k]).floor());
            }
        }
        self.moved = [0.0; 2];
        if before.1 && self.there {
            self.moved = [self.mouse[0] - before.0[0], self.mouse[1] - before.0[1]];
        }
        self.wheel = 0.0;
        if open {
            self.wheel = input.wheel[0] as f32 - input.wheel[1] as f32;
        }
        let dt = self.dt;
        for q in 0..256 {
            let raw = input.focused && input.down[q];
            let was = self.keys[q];
            self.keys[q] = raw && (was || open && !self.raw[q]);
            self.raw[q] = raw;
            self.keys_for[q] = match (self.keys[q], was) {
                (false, _) => -1.0,
                (true, false) => 0.0,
                (true, true) => self.keys_for[q] + dt,
            };
        }
        for k in 0..2 {
            self.down[k] = self.keys[k + 1];
            self.held_for[k] = self.keys_for[k + 1];
            self.clicked[k] = self.held_for[k] == 0.0;
        }
        if self.clicked[0] {
            let (count, when, at) = self.clicks;
            let (dx, dy) = (self.mouse[0] - at[0], self.mouse[1] - at[1]);
            let again = self.time - when < 0.3 && dx * dx + dy * dy < 36.0;
            self.clicks = (if again { count + 1 } else { 1 }, self.time, self.mouse);
            self.dragged = 0.0;
        } else if self.down[0] {
            let at = self.clicks.2;
            let far = (self.mouse[0] - at[0]).hypot(self.mouse[1] - at[1]);
            self.dragged = self.dragged.max(far);
        }
        self.text.clear();
        if open {
            self.text.push_str(&input.text);
        }
    }

    /// The left button is held and the mouse went at least this far with it, in pixels.
    pub fn dragging(&self, far: f32) -> bool {
        self.down[0] && self.dragged >= far
    }

    /// The left button went down for the second time in a moment.
    pub fn doubled(&self) -> bool {
        self.clicked[0] && self.clicks.0 == 2
    }

    /// A window and the ones in it, in the order they are drawn.
    fn branch(&self, k: usize, out: &mut Vec<usize>) {
        out.push(k);
        for (n, w) in self.windows.iter().enumerate().skip(k + 1) {
            if w.inside == Some(k) {
                self.branch(n, out);
            }
        }
    }

    pub(super) fn order(&self) -> Vec<usize> {
        let mut r = Vec::with_capacity(self.windows.len());
        for k in 0..self.windows.len() {
            if self.windows[k].inside.is_none() {
                self.branch(k, &mut r);
            }
        }
        r
    }

    fn scroll(&mut self, under: Option<usize>) {
        if self.wheel == 0.0 || self.key(key::CONTROL) || self.key(key::SHIFT) {
            return;
        }
        let mut at = under;
        while let Some(k) = at {
            let w = &self.seen[k];
            if let Some(s) = self
                .scrolls
                .get_mut(&w.id)
                .filter(|s| w.scrolls && s.most > 0.0)
            {
                let step = (5.0 * self.line)
                    .min((w.rect[3] - w.rect[1]) * 0.67)
                    .trunc();
                s.wanted = Some(s.now - self.wheel * step);
                return;
            }
            at = w.inside;
        }
    }

    /// After everything was put: a click on nothing closes the lists that are open.
    pub fn end(&mut self) {
        let appears = self.popups.last().is_some_and(|p| p.opened == self.frame);
        if self.active != 0 || self.hovered != 0 && !self.hovered_off || appears {
            return;
        }
        let root = self.seen.iter().find(|w| w.id == self.over);
        let root = root.map_or(0, |w| w.root);
        if self.clicked[0] && self.over != 0 {
            self.close_over(root);
            self.set_active(NOTHING);
            self.alive = NOTHING;
        }
        if self.hovered == 0 && self.clicked[1] && !self.popups.last().is_some_and(|p| p.asks) {
            self.close_over(root);
        }
    }

    fn close_over(&mut self, root: Id) {
        let keep = self.popups.iter().position(|p| p.id == root);
        self.popups.truncate(keep.map_or(0, |k| k + 1));
    }

    pub fn key(&self, k: usize) -> bool {
        self.keys[k]
    }

    /// Just now, or again because it is held.
    pub fn key_again(&self, k: usize) -> bool {
        let t = self.keys_for[k];
        t >= 0.0 && repeats(t - self.dt, t)
    }

    pub fn key_pressed(&self, k: usize) -> bool {
        self.keys_for[k] == 0.0
    }

    pub(super) fn clicks_in_a_row(&self) -> i32 {
        self.clicks.0
    }

    pub fn id(&self, name: &str) -> Id {
        mixed(self.ids.last().copied().unwrap_or(0), name.as_bytes())
    }

    pub fn push(&mut self, name: &str) {
        self.ids.push(self.id(name));
    }

    pub fn push_number(&mut self, n: u64) {
        let seed = self.ids.last().copied().unwrap_or(0);
        self.ids.push(mixed(seed, &n.to_le_bytes()));
    }

    pub fn pop(&mut self) {
        self.ids.pop();
    }

    fn open_window(&mut self, id: Id, r: Rect, inside: Option<usize>, list: &List, scrolls: bool) {
        let host = match inside {
            Some(k) => self.windows[k].clip,
            None => [0.0, 0.0, self.screen[0], self.screen[1]],
        };
        let inner = [
            (r[0] + 0.5).floor(),
            (r[1] + 0.5).floor(),
            r[2].floor(),
            r[3].floor(),
        ];
        let mut clip = both(inner, host);
        clip[2] = clip[2].max(clip[0]);
        clip[3] = clip[3].max(clip[1]);
        let k = self.windows.len();
        let list = self
            .spare
            .pop()
            .unwrap_or_else(|| List::new(list.fonts.clone()));
        self.windows.push(Window {
            id,
            inside,
            root: inside.map_or(k, |i| self.windows[i].root),
            rect: both(r, host),
            clip,
            scrolls,
            list,
        });
        self.now.push(k);
        self.ids.push(id);
        if scrolls {
            let tall = r[3] - r[1];
            let s = self.scrolls.entry(id).or_default();
            s.most = (s.tall - tall).max(0.0);
            let to = s.wanted.take().unwrap_or(s.now).max(0.0).round();
            s.now = to.min(s.most);
        }
    }

    /// The whole screen.
    pub(super) fn begin_screen(&mut self, name: &str, list: &List) {
        self.ids.clear();
        let all = [0.0, 0.0, self.screen[0], self.screen[1]];
        self.open_window(self.id(name), all, None, list, false);
    }

    /// Over everything, and the mouse goes through it.
    pub(super) fn begin_over(&mut self, list: &List) {
        let all = [0.0, 0.0, self.screen[0], self.screen[1]];
        self.open_window(0, all, None, list, false);
        if let Some(w) = self.windows.last_mut() {
            w.rect = [0.0; 4];
        }
    }

    /// A part of the window in use that scrolls.
    pub(super) fn begin_part(&mut self, name: &str, at: At, size: At, list: &List) {
        let r = placed(at, size);
        let id = self.id(name) ^ 2;
        self.open_window(id, r, self.now.last().copied(), list, true);
    }

    /// False: it is not open.
    pub(super) fn begin_popup(&mut self, name: &str, at: At, size: At, list: &List) -> bool {
        let (id, frame) = (self.id(name) ^ 4, self.frame);
        let Some(p) = self.popups.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        p.drawn = frame;
        let scrolls = !p.asks;
        self.open_window(id, placed(at, size), None, list, scrolls);
        true
    }

    pub(super) fn end_window(&mut self) {
        self.now.pop();
        self.ids.pop();
    }

    pub(super) fn window(&self) -> Option<usize> {
        self.now.last().copied()
    }

    /// How tall everything in the window is, for how far it scrolls.
    pub(super) fn content(&mut self, tall: f32) {
        if let Some(&k) = self.now.last() {
            let id = self.windows[k].id;
            self.scrolls.entry(id).or_default().tall = tall.trunc();
        }
    }

    pub fn scrolled(&self) -> f32 {
        let Some(&k) = self.now.last() else {
            return 0.0;
        };
        self.scrolls.get(&self.windows[k].id).map_or(0.0, |s| s.now)
    }

    /// Of the window in use, from the next frame on.
    pub(super) fn scroll_to(&mut self, y: f32) {
        if let Some(&k) = self.now.last() {
            let id = self.windows[k].id;
            self.scrolls.entry(id).or_default().wanted = Some(y);
        }
    }

    /// Of a part that `begin_part` is about to open.
    pub(super) fn scroll_part(&mut self, name: &str, y: f32) {
        let id = self.id(name) ^ 2;
        self.scrolls.entry(id).or_default().wanted = Some(y);
    }

    /// `asks`: nothing else answers while it is open.
    pub fn open_popup(&mut self, name: &str, asks: bool) {
        let id = self.id(name) ^ 4;
        // it takes the place of the others, but for the one it is opened from
        let from = self.now.first().map(|k| self.windows[*k].id);
        let keep = self.popups.iter().position(|p| Some(p.id) == from);
        self.popups.truncate(keep.map_or(0, |k| k + 1));
        self.popups.push(Popup {
            id,
            opened: self.frame,
            drawn: 0,
            asks,
        });
    }

    /// The one being drawn.
    pub fn close_popup(&mut self) {
        let Some(&k) = self.now.last() else { return };
        let id = self.windows[self.windows[k].root].id;
        if let Some(n) = self.popups.iter().position(|p| p.id == id) {
            self.popups.truncate(n);
        }
    }

    pub fn any_popup(&self) -> bool {
        !self.popups.is_empty()
    }

    /// The popup in use is new in this frame.
    pub fn appears(&self) -> bool {
        self.popups
            .last()
            .is_some_and(|p| p.drawn == self.frame && !self.seen.iter().any(|w| w.id == p.id))
    }

    /// Another window takes everything.
    fn blocked(&self, root: Id) -> bool {
        let Some(p) = self.popups.last() else {
            return false;
        };
        p.id != root && self.seen.iter().any(|w| w.id == p.id)
    }

    pub(super) fn clip(&self) -> Rect {
        let Some(&k) = self.now.last() else {
            return [0.0; 4];
        };
        self.windows[k].clip
    }

    /// The mouse is in the window in use, and nothing open over it takes it.
    pub fn in_window(&self) -> bool {
        let Some(&k) = self.now.last() else {
            return false;
        };
        let w = &self.windows[k];
        w.id == self.over && !self.blocked(self.windows[w.root].id)
    }

    pub fn mouse_in(&self, r: Rect) -> bool {
        self.there && has(both(r, self.clip()), self.mouse)
    }

    pub(super) fn set_active(&mut self, id: Id) {
        if self.active != 0 && self.active != id {
            self.let_go();
        }
        if self.active != id {
            self.fresh = true;
            self.edited = false;
        }
        self.active = id;
        self.alive = id;
        self.shares = false;
    }

    pub(super) fn let_go(&mut self) {
        if self.active != 0 {
            self.gone = Gone {
                id: self.active,
                until: self.frame + u64::from(self.item.id != self.active),
                edited: self.edited,
            };
        }
        self.active = 0;
        self.edited = false;
        self.shares = false;
    }

    pub(super) fn mark_edited(&mut self) {
        self.edited = true;
    }

    /// False: it is out of sight and cannot answer.
    pub(super) fn put(&mut self, id: Id, r: Rect) -> bool {
        if self.active == id {
            self.alive = id;
        }
        let seen = meets(r, self.clip()) || self.active == id || self.active_before == id;
        self.item = Item {
            id,
            under: seen && self.mouse_in(r),
            off: self.off > 0,
        };
        seen
    }

    /// The mouse is on it and it may answer: the first one put there is the one that does.
    pub(super) fn hovers(&mut self, id: Id) -> bool {
        let Some(&k) = self.now.last() else {
            return false;
        };
        if self.windows[k].id != self.over
            || !self.item.under
            || self.hovered != 0 && self.hovered != id
            || self.active != 0 && self.active != id && !self.shares
        {
            return false;
        }
        if self.blocked(self.windows[self.windows[k].root].id) {
            self.hovered_off = true;
            return false;
        }
        self.hovered = id;
        if self.item.off {
            if self.active == id {
                self.let_go();
            }
            self.hovered_off = true;
            return false;
        }
        true
    }

    /// Something that is pressed and let go. True when that is done.
    pub fn press(&mut self, id: Id, r: Rect) -> bool {
        if !self.put(id, r) {
            return false;
        }
        let mut pressed = false;
        let hovers = self.hovers(id);
        if hovers {
            if self.clicked[0] && self.active != id {
                self.set_active(id);
                pressed = self.repeat;
            } else if self.repeat && self.active == id && self.held_for[0] > 0.0 {
                let (was, t) = (self.held_for[0] - self.dt, self.held_for[0]);
                pressed = t > REPEAT_AFTER && repeats(was, t);
            }
        }
        if self.active == id && !self.down[0] {
            pressed |= hovers && !self.repeat;
            self.let_go();
        }
        pressed
    }

    /// Of the last one put, as the following ones.
    pub fn is_over(&self) -> bool {
        self.item.under
            && !self.item.off
            && (self.active == 0 || self.active == self.item.id || self.shares)
            && self.in_window()
    }

    pub fn is_held(&self) -> bool {
        self.active != 0 && self.active == self.item.id
    }

    pub fn is_taken(&self) -> bool {
        self.is_held() && self.active_before != self.item.id
    }

    pub fn is_let_go(&self) -> bool {
        self.gone.id != 0 && self.gone.id == self.item.id && self.gone.until >= self.frame
    }

    pub fn is_let_go_changed(&self) -> bool {
        self.is_let_go() && self.gone.edited
    }

    /// The mouse has been on it for a moment.
    pub fn rests(&mut self) -> bool {
        if !self.is_over() {
            return false;
        }
        self.tip.0 = self.item.id;
        self.tip.1 >= TIP_AFTER
    }

    pub fn item(&self) -> Id {
        self.item.id
    }

    /// Something took what was typed in the last frame.
    pub fn typing(&self) -> bool {
        self.writes.1
    }

    pub fn holds_any(&self) -> bool {
        self.active != 0
    }
}

fn placed(at: At, size: At) -> Rect {
    let (x, y) = (at[0].trunc(), at[1].trunc());
    [x, y, x + size[0].trunc(), y + size[1].trunc()]
}

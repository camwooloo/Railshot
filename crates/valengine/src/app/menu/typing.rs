//! A line of text that is written: the caret, what is selected, the clipboard and going back, as in Dear ImGui.
use super::desk::{Cursor, Desk, Id, has, key};
use crate::ui::fonts::Font;
use crate::ui::list::{List, WHITE, rgba};

/// The clipboard of the computer.
pub trait Clipboard {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str);
}

/// One that only this program knows.
impl Clipboard for String {
    fn read(&mut self) -> Option<String> {
        Some(self.clone())
    }
    fn write(&mut self, text: &str) {
        text.clone_into(self);
    }
}

/// The one being written, or the last one that was.
#[derive(Default)]
pub struct Typing {
    id: Id,
    /// Letters and not bytes, so that a place in it is always between two of them.
    text: Vec<char>,
    caret: usize,
    from: usize,
    to: usize,
    before: String,
    undone: Vec<(Vec<char>, usize)>,
    redone: Vec<(Vec<char>, usize)>,
    scrolled: f32,
    follow: bool,
    blink: f32,
    /// All of it was selected by the click that is still held.
    locked: bool,
}

pub struct Look<'a> {
    pub font: Font,
    /// In pixels.
    pub size: f32,
    pub place: [f32; 4],
    /// From the left and from the top to the letters.
    pub inside: [f32; 2],
    /// Instead of the text when there is none.
    pub hint: &'a str,
    /// Bytes it may have.
    pub most: usize,
    pub number: bool,
    pub selects_all: bool,
    /// The caret goes after the last letter, once.
    pub to_end: bool,
}

const TEXT: u32 = rgba(236, 232, 225, 255);
const HINT: u32 = rgba(236, 232, 225, 128);
const SELECTED: u32 = rgba(31, 232, 173, 89);

fn blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{3000}')
}

fn divides(c: char) -> bool {
    ",;(){}[]|\n\r!\\.".contains(c)
}

fn word_from_right(t: &[char], k: usize) -> bool {
    if k == 0 || k >= t.len() {
        return k > 0 && blank(t[k - 1]) | divides(t[k - 1]);
    }
    let (p, c) = (t[k - 1], t[k]);
    (blank(p) || divides(p)) && !(divides(c) || blank(c)) || divides(c) && !divides(p)
}

fn word_from_left(t: &[char], k: usize) -> bool {
    if k == 0 || k >= t.len() {
        return false;
    }
    let (p, c) = (t[k], t[k - 1]);
    blank(p) && !(divides(c) || blank(c)) || divides(c) && !divides(p)
}

fn word_left(t: &[char], mut k: usize) -> usize {
    k = k.saturating_sub(1);
    while k > 0 && !word_from_right(t, k) {
        k -= 1;
    }
    k
}

fn word_right(t: &[char], k: usize) -> usize {
    let mut k = (k + 1).min(t.len());
    while k < t.len() && !word_from_right(t, k) {
        k += 1;
    }
    k
}

/// None: it is not written there.
fn allowed(c: char, number: bool) -> Option<char> {
    if (c as u32) < 32 || c == '\u{7F}' || ('\u{E000}'..='\u{F8FF}').contains(&c) {
        return None;
    }
    if !number {
        return Some(c);
    }
    let c = match c {
        ',' => '.',
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFF01 + 0x21)?,
        _ => c,
    };
    (c.is_ascii_digit() || ".-+*/".contains(c)).then_some(c)
}

impl Typing {
    fn bytes(&self) -> usize {
        self.text.iter().map(|c| c.len_utf8()).sum()
    }

    fn whole(&self) -> String {
        self.text.iter().collect()
    }

    fn keep(&mut self) {
        self.undone.push((self.text.clone(), self.caret));
        if self.undone.len() > 99 {
            self.undone.remove(0);
        }
        self.redone.clear();
    }

    fn chosen(&self) -> (usize, usize) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    fn erase_chosen(&mut self) {
        let (a, b) = self.chosen();
        if a != b {
            self.text.drain(a..b);
            self.caret = a;
        }
        (self.from, self.to) = (self.caret, self.caret);
    }

    fn write(&mut self, letters: &[char], most: usize) {
        let (a, b) = self.chosen();
        let goes: usize = self.text[a..b].iter().map(|c| c.len_utf8()).sum();
        let comes: usize = letters.iter().map(|c| c.len_utf8()).sum();
        if self.bytes() - goes + comes + 1 > most {
            return;
        }
        self.keep();
        self.erase_chosen();
        let at = self.caret;
        self.text.splice(at..at, letters.iter().copied());
        self.caret += letters.len();
        (self.from, self.to) = (self.caret, self.caret);
        self.moved();
    }

    fn moved(&mut self) {
        self.follow = true;
        self.blink = -0.3;
    }

    /// `shift`: what is passed over is selected.
    fn go(&mut self, to: usize, shift: bool) {
        if shift {
            if self.from == self.to {
                self.from = self.caret;
            }
            self.to = to;
        } else {
            (self.from, self.to) = (to, to);
        }
        self.caret = to;
        self.moved();
    }

    fn select_all(&mut self) {
        self.from = 0;
        self.to = self.text.len();
        self.caret = self.to;
    }

    /// The place between two letters nearest to there.
    fn place_at(&self, list: &List, look: &Look, x: f32) -> usize {
        let mut at = 0.0;
        for (k, c) in self.text.iter().enumerate() {
            let w = list
                .fonts
                .measure(look.font, look.size, c.encode_utf8(&mut [0; 4]))[0];
            if x < at + w {
                return if x < at + w / 2.0 { k } else { k + 1 };
            }
            at += w;
        }
        self.text.len()
    }

    fn start(&mut self, id: Id, text: &str) {
        let same = self.id == id && self.whole() == text;
        self.id = id;
        text.clone_into(&mut self.before);
        self.scrolled = 0.0;
        self.blink = -0.3;
        if !same {
            self.text = text.chars().collect();
            (self.caret, self.from, self.to) = (0, 0, 0);
            self.undone.clear();
            self.redone.clear();
        }
    }

    /// The same keys as in any other program. True: it is over. The second one: the text goes back to what it was.
    fn keys(&mut self, desk: &Desk, clips: &mut dyn Clipboard, look: &Look) -> (bool, bool) {
        let (shift, control) = (desk.key(key::SHIFT), desk.key(key::CONTROL));
        let again = |k: usize| desk.key_again(k);
        let with = |k: u8| control && desk.key_again(k as usize);
        let has_some = self.from != self.to;
        let len = self.text.len();
        let cut = with(b'X') || shift && again(key::DELETE);
        if again(key::LEFT) {
            let to = if control {
                word_left(&self.text, self.caret)
            } else if has_some && !shift {
                self.chosen().0
            } else {
                self.caret.saturating_sub(1)
            };
            self.go(to, shift);
        } else if again(key::RIGHT) {
            let to = if control {
                word_right(&self.text, self.caret)
            } else if has_some && !shift {
                self.chosen().1
            } else {
                (self.caret + 1).min(len)
            };
            self.go(to, shift);
        } else if again(key::HOME) {
            self.go(0, shift);
        } else if again(key::END) {
            self.go(len, shift);
        } else if again(key::DELETE) && !cut || again(key::BACK) {
            let back = again(key::BACK);
            if !has_some {
                let to = match (back, control) {
                    (true, true) => word_left(&self.text, self.caret),
                    (true, false) => self.caret.saturating_sub(1),
                    (false, true) => word_right(&self.text, self.caret),
                    (false, false) => (self.caret + 1).min(len),
                };
                (self.from, self.to) = (self.caret, to);
            }
            if self.from != self.to {
                self.keep();
                self.erase_chosen();
            }
            self.moved();
        } else if desk.key_again(key::ENTER) {
            return (true, false);
        } else if desk.key_again(key::ESCAPE) {
            return (true, true);
        } else if with(b'Z') && !shift {
            if let Some((t, caret)) = self.undone.pop() {
                self.redone
                    .push((std::mem::replace(&mut self.text, t), self.caret));
                self.go(caret, false);
            }
        } else if with(b'Y') || with(b'Z') {
            if let Some((t, caret)) = self.redone.pop() {
                self.undone
                    .push((std::mem::replace(&mut self.text, t), self.caret));
                self.go(caret, false);
            }
        } else if control && desk.key_pressed(b'A' as usize) {
            self.select_all();
            self.follow = true;
        } else if cut
            || control && (desk.key_pressed(b'C' as usize) || desk.key_pressed(key::INSERT))
        {
            let (a, b) = if has_some { self.chosen() } else { (0, len) };
            clips.write(&self.text[a..b].iter().collect::<String>());
            if cut {
                (self.from, self.to) = (a, b);
                self.keep();
                self.erase_chosen();
                self.moved();
            }
        } else if (with(b'V') || shift && again(key::INSERT))
            && let Some(t) = clips.read()
        {
            let letters: Vec<char> = t.chars().filter_map(|c| allowed(c, look.number)).collect();
            if !letters.is_empty() {
                self.write(&letters, look.most);
            }
        }
        (false, false)
    }

    /// Puts it, and writes in it what is typed. True: the text is another one.
    pub fn show(
        &mut self,
        desk: &mut Desk,
        clips: &mut dyn Clipboard,
        list: &mut List,
        id: Id,
        text: &mut String,
        look: &Look,
    ) -> bool {
        let r = look.place;
        if !desk.put(id, r) {
            return false;
        }
        let over = desk.hovers(id);
        if over {
            desk.cursor = Cursor::Text;
        }
        let clicked = over && desk.clicked[0];
        let asked = desk.given == id && desk.active != id;
        let starts = clicked || asked;
        let mut all = false;
        if starts && desk.active != id {
            self.start(id, text);
            all = look.selects_all || asked || desk.key(key::CONTROL);
            desk.set_active(id);
        }
        let mut over_now = desk.active == id && desk.clicked[0] && !starts;
        let mut changed = false;
        let mut shows = desk.active == id;
        if desk.active == id {
            self.follow_mouse(desk, list, look, over, all);
            if !(asked || desk.key(key::CONTROL) && !desk.key(key::ALT)) {
                let typed = std::mem::take(&mut desk.text);
                for c in typed.chars().filter_map(|c| allowed(c, look.number)) {
                    self.write(&[c], look.most);
                }
            }
            desk.text.clear();
            desk.writes.0 = true;
            if !desk.fresh && !over_now {
                let (done, back) = self.keys(desk, clips, look);
                over_now = done;
                if back {
                    shows = false;
                    self.text = self.before.chars().collect();
                    self.caret = self.caret.min(self.text.len());
                    (self.from, self.to) = (self.caret, self.caret);
                }
            }
            if look.to_end {
                self.caret = self.text.len();
                (self.from, self.to) = (self.caret, self.caret);
            }
            let now = self.whole();
            if now != *text {
                *text = now;
                changed = true;
                desk.mark_edited();
            }
        }
        if over_now {
            desk.let_go();
        }
        self.draw(list, text, look, shows, desk.dt);
        changed
    }

    fn follow_mouse(&mut self, desk: &mut Desk, list: &List, look: &Look, over: bool, all: bool) {
        desk.shares = !desk.down[0];
        let x = desk.mouse[0] - look.place[0] - look.inside[0] + self.scrolled;
        if all {
            self.select_all();
            self.locked = true;
        } else if desk.clicked[0] && over && desk.clicks_in_a_row() >= 2 && !desk.key(key::SHIFT) {
            if desk.clicks_in_a_row() % 2 == 0 {
                let at = self.place_at(list, look, x);
                let from = if at > 0 { word_left(&self.text, at) } else { 0 };
                let mut to = (from + 1).min(self.text.len());
                while to < self.text.len() && !word_from_left(&self.text, to) {
                    to += 1;
                }
                (self.from, self.to, self.caret) = (from, to, to);
            } else {
                self.select_all();
            }
            self.blink = -0.3;
        } else if desk.clicked[0] && !self.locked {
            if over {
                let at = self.place_at(list, look, x);
                self.go(at, desk.key(key::SHIFT));
            }
        } else if desk.down[0] && !self.locked && desk.moved != [0.0; 2] {
            let at = self.place_at(list, look, x);
            self.go(at, true);
        }
        if !desk.down[0] {
            self.locked = false;
        }
    }

    fn draw(&mut self, list: &mut List, text: &str, look: &Look, shows: bool, dt: f32) {
        let r = look.place;
        let wide = |list: &List, t: &[char]| {
            let t: String = t.iter().collect();
            list.fonts.measure(look.font, look.size, &t)[0]
        };
        let at = [r[0] + look.inside[0], r[1] + look.inside[1]];
        let mut scrolled = 0.0;
        list.push_clip([r[0], r[1]], [r[2], r[3]], true);
        let caret = if shows {
            wide(list, &self.text[..self.caret])
        } else {
            0.0
        };
        if shows {
            if std::mem::take(&mut self.follow) {
                let (all, seen) = (r[2] - r[0], r[2] - r[0] - look.inside[0]);
                if caret < self.scrolled {
                    self.scrolled = (caret - all * 0.25).max(0.0).trunc();
                } else if caret - seen >= self.scrolled {
                    self.scrolled = (caret - seen + all * 0.25).trunc();
                }
            }
            scrolled = self.scrolled;
            let (a, b) = self.chosen();
            if a != b {
                let x = at[0] - scrolled + wide(list, &self.text[..a]);
                let to = x + wide(list, &self.text[a..b]);
                let top = (at[1] - 1.0).max(r[1]);
                let low = (at[1] + 2.0 + look.size).min(r[3]);
                list.rect([x.max(r[0]), top], [to.min(r[2]), low], SELECTED);
            }
        }
        let (shown, color) = if text.is_empty() {
            (look.hint, HINT)
        } else {
            (text, TEXT)
        };
        list.text(
            look.font,
            look.size,
            [at[0] - scrolled, at[1]],
            color,
            shown,
        );
        if shows {
            self.blink += dt;
            let x = (at[0] + caret - scrolled).trunc();
            let y = (at[1] + look.size).trunc();
            let on = self.blink <= 0.0 || self.blink % 1.2 <= 0.8;
            if on && has([r[0], r[1] - look.size, r[2], r[3] + look.size], [x, y]) {
                list.rect([x, y - look.size + 1.0], [x + 1.0, y - 1.0], WHITE);
            }
        }
        list.pop_clip();
    }
}

//! The rows of a list: sliders, pairs of buttons, lists to choose from, colors and keys.
use super::desk::key;
use super::kit::{
    BOTTOM, Look, MenuKit, SOFT, accent, bone, hex, hue_of, ink, of_hue, packed, plain,
};
use super::typing::Look as Field;
use crate::ui::game::art::{Face, HudColor, HudSound};
use crate::ui::game::shapes::blend;
use crate::ui::list::{At, WHITE, rgba};

/// What is left at the sides of a row of actions and of keys.
const LABEL: f32 = 24.0;
const RIGHT: f32 = 20.0;
const TEXT: f32 = 11.5;
const BLACK: u32 = rgba(0, 0, 0, 255);
const CLEAR: u32 = rgba(0, 0, 0, 0);

#[derive(Clone, Copy)]
struct Row {
    y: f32,
    tall: f32,
}

/// What a number may be, and how it is written.
#[derive(Clone, Copy)]
pub struct Span<'a> {
    pub least: f32,
    pub most: f32,
    pub decimals: usize,
    /// What the number 0 is called.
    pub zero: Option<&'a str>,
    pub unit: &'a str,
}

pub const fn span(least: f32, most: f32, decimals: usize) -> Span<'static> {
    Span {
        least,
        most,
        decimals,
        zero: None,
        unit: "",
    }
}

fn written(v: f32, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        return s.trim_end_matches('0').trim_end_matches('.').into();
    }
    s
}

/// The number a text starts with.
pub fn number_in(text: &str) -> Option<f32> {
    let t = text.trim_start().replace(',', ".");
    let good = |n: &usize| t.get(..*n).is_some_and(|t| t.parse::<f32>().is_ok());
    let end = (1..=t.len()).rev().find(good)?;
    t[..end].parse().ok().filter(|n: &f32| n.is_finite())
}

/// The key clicked in a row of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyClick {
    Choose(usize),
    Clear(usize),
}

impl MenuKit {
    /// How tall what is in a row is.
    fn high(&self) -> f32 {
        if self.slim { 32.0 } else { 40.0 }
    }

    /// Where it ends.
    fn edge(&self) -> f32 {
        self.left + self.wide - if self.slim { 6.0 } else { 20.0 }
    }

    fn shade(&self, c: HudColor) -> HudColor {
        c.faded(self.dim)
    }

    /// The list of rows in the middle.
    pub fn begin_list(&mut self, name: &str, top: f32) {
        self.left = self.list_left();
        self.wide = self.list_wide();
        self.begin_area(name, [self.left, top], [self.wide, BOTTOM - top]);
        self.y = 0.0;
    }

    /// The same rows, tighter, in a column of a screen with a layout of its own.
    pub fn begin_panel(&mut self, name: &str, at: At, size: At) {
        self.slim = true;
        self.left = at[0];
        self.wide = size[0];
        self.begin_area(name, at, size);
        self.y = 0.0;
    }

    pub fn end_list(&mut self) {
        self.enabled(true);
        self.is_inside = false;
        self.slim = false;
        self.end_area(self.y);
    }

    /// For the rows that follow.
    pub fn enabled(&mut self, on: bool) {
        if on == (self.dim == 1.0) {
            return;
        }
        if on {
            self.desk.off -= 1;
        } else {
            self.desk.off += 1;
        }
        self.dim = if on { 1.0 } else { 0.35 };
    }

    /// The rows that follow depend on the one above.
    pub fn inside(&mut self, on: bool) {
        self.is_inside = on;
    }

    /// The last control has just been let go with another value.
    pub fn is_settled(&self) -> bool {
        self.settled
    }

    pub fn section(&mut self, name: &str) {
        let slim = self.slim;
        if self.y > 0.0 {
            self.y += if slim { 8.0 } else { 16.0 };
        }
        let at = [
            self.left,
            self.area_top() + self.y + if slim { 2.0 } else { 6.0 },
        ];
        let points = if slim { 13.0 } else { 16.0 };
        let name = plain(name);
        self.art.text(Face::Title, points, at, &name, bone(1.0));
        self.y += if slim { 32.0 } else { 44.0 };
    }

    pub fn note(&mut self, text: &str) {
        let (points, over, under) = if self.slim {
            (10.5, 4.0, 8.0)
        } else {
            (TEXT, 9.0, 20.0)
        };
        let at = [self.left + 2.0, self.area_top() + self.y + over];
        let wide = self.wide - 4.0;
        self.y += self.paragraph(Face::Regular, points, at, wide, text, bone(0.6)) + under;
    }

    /// The round "i" next to a name.
    fn info(&mut self, at: At, hint: &str) {
        let (c, r) = (self.shade(bone(0.35)).packed(), 9.0 * self.art.unit());
        let p = self.pixels(at);
        self.art.list.disc(p, r, c, 0);
        let c = self.shade(bone(1.0));
        self.middle(Face::Bold, 10.0, at, "i", c);
        self.desk.push(hint);
        self.zone_with("info", at.map(|v| v - 11.0), [22.0, 22.0], None, None);
        self.desk.pop();
        if self.over() {
            self.bubble(hint);
        }
    }

    /// Behind a row: it lights up while the mouse is over it.
    fn plate(&mut self, at: At, size: At, name: &str) {
        let (p, q) = (
            self.pixels(at),
            self.pixels([at[0] + size[0], at[1] + size[1]]),
        );
        let over = self.dim == 1.0
            && self.desk.in_window()
            && self.desk.mouse_in([p[0], p[1], q[0], q[1]]);
        let (target, rate) = if over { (1.0, 26.0) } else { (0.0, 12.0) };
        let w = self.glide(name, target, rate);
        let fill = self.shade(bone(0.05 + 0.045 * w));
        self.art.soft_panel(at, size, SOFT + 2.0, fill);
    }

    fn row(&mut self, name: &str, hint: Option<&str>) -> Row {
        let tall = if self.slim { 44.0 } else { 56.0 };
        self.tall_row(name, hint, tall)
    }

    fn tall_row(&mut self, name: &str, hint: Option<&str>, tall: f32) -> Row {
        let y = self.area_top() + self.y;
        let half = y + tall / 2.0;
        self.y += tall + 4.0;
        let mut x = self.left;
        if self.is_inside {
            self.art
                .rect([x + 16.0, y - 4.0], [1.0, tall / 2.0 + 4.0], bone(0.3));
            self.art.rect([x + 16.0, half], [18.0, 2.0], bone(0.6));
            x += 34.0;
        }
        self.plate([x, y], [self.left + self.wide - x, tall], name);
        let label = name.split("##").next().unwrap_or(name);
        let mut points = if self.slim { 10.5 } else { TEXT };
        let inside = if self.slim { 12.0 } else { LABEL };
        // next to a pair of buttons
        let taken = if hint.is_some() { 30.0 } else { 0.0 };
        let room = self.edge() - 376.0 - x - inside - taken;
        let mut size = self.measure_text(Face::Regular, points, label);
        if !self.slim && size[0] > room {
            points *= room / size[0];
            size = self.measure_text(Face::Regular, points, label);
        }
        let (at, c) = ([x + inside, half - size[1] / 2.0], self.shade(bone(1.0)));
        self.art.text(Face::Regular, points, at, label, c);
        if let Some(h) = hint {
            self.info([x + inside + size[0] + 13.0, half], h);
        }
        self.settled = false;
        Row { y, tall }
    }

    pub(super) fn field(&mut self, at: At, size: At, over: bool, lit: bool) {
        let fill = match (lit, over) {
            (true, _) => 0.24,
            (_, true) => 0.17,
            _ => 0.1,
        };
        let fill = self.shade(bone(fill));
        (self.art).soft_panel(at, size, SOFT.min(size[1] * 0.3), fill);
    }

    /// One of two, side by side: the mark slides from one to the other.
    fn choose(&mut self, names: [&str; 2], second: &mut bool, r: Row) -> bool {
        let mut changed = false;
        let place = self.glide("choice", if *second { 1.0 } else { 0.0 }, 24.0);
        let size = [if self.slim { 100.0 } else { 150.0 }, self.high()];
        let all = [2.0 * size[0], size[1]];
        let at = [self.edge() - all[0], r.y + (r.tall - size[1]) / 2.0];
        let round = SOFT.min(size[1] * 0.3);
        let fill = self.shade(bone(0.09));
        self.art.soft_panel(at, all, round, fill);
        let mark = [at[0] + 3.0 + place * size[0], at[1] + 3.0];
        let fill = self.shade(bone(0.96));
        (self.art).soft_panel(mark, size.map(|v| v - 6.0), round - 2.0, fill);
        for (k, name) in names.into_iter().enumerate() {
            let at = [at[0] + k as f32 * size[0], at[1]];
            let is = k == 1;
            if self.zone(["first", "second"][k], at, size) && *second != is {
                *second = is;
                changed = true;
            }
            let under = if is { place } else { 1.0 - place };
            let wide = self.text_wide(Face::Medium, TEXT, name);
            let points = TEXT * ((size[0] - 14.0) / wide).min(1.0);
            let c = blend(bone(self.warm_between(0.66, 1.0)), ink(1.0), under);
            let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
            let c = self.shade(c);
            self.middle(Face::Medium, points, middle, name, c);
        }
        self.settled = changed;
        changed
    }

    /// A switch. The whole right end of the row turns it.
    fn switch(&mut self, on: &mut bool, r: Row) -> bool {
        const SIZE: At = [58.0, 32.0];
        let at = [self.edge() - SIZE[0], r.y + (r.tall - SIZE[1]) / 2.0];
        let zone = [at[0] - 40.0, r.y];
        let changed = self.zone("switch", zone, [SIZE[0] + 50.0, r.tall]);
        *on ^= changed;
        let t = self.glide("choice", f32::from(u8::from(*on)), 24.0);
        let fill = blend(bone(0.16 + 0.08 * self.warm()), accent(1.0), t);
        let fill = self.shade(fill);
        self.art.soft_panel(at, SIZE, SIZE[1] / 2.0, fill);
        let x = at[0] + SIZE[1] / 2.0 + t * (SIZE[0] - SIZE[1]);
        let c = self.shade(blend(bone(0.9), ink(1.0), t));
        let r = 11.0 + self.held();
        self.art.disc([x, at[1] + SIZE[1] / 2.0], r, c);
        self.settled = changed;
        changed
    }

    /// `hint`: what the round "i" next to the name says.
    pub fn on_off(&mut self, name: &str, on: &mut bool, hint: Option<&str>) -> bool {
        let r = self.row(name, hint);
        self.desk.push(name);
        let changed = self.switch(on, r);
        self.desk.pop();
        changed
    }

    /// The settings are numbers.
    pub fn on_off_number(&mut self, name: &str, on: &mut f32, hint: Option<&str>) -> bool {
        let mut is = *on > 0.0;
        if !self.on_off(name, &mut is, hint) {
            return false;
        }
        *on = f32::from(u8::from(is));
        true
    }

    /// One of two, by the number 0 or 1.
    pub fn pair(&mut self, name: &str, v: &mut f32, names: [&str; 2], hint: Option<&str>) -> bool {
        let r = self.row(name, hint);
        self.desk.push(name);
        let mut second = *v > 0.0;
        let changed = self.choose(names, &mut second, r);
        *v = f32::from(u8::from(second));
        self.desk.pop();
        changed
    }

    fn track(&mut self, at: At, wide: f32, part: &mut f32) -> bool {
        let place = [at[0] - 9.0, at[1] - 14.0];
        let hover = Some(HudSound::SubtabHover);
        self.zone_with("track", place, [wide + 18.0, 28.0], hover, None);
        let holds = self.desk.is_held();
        let u = self.art.unit();
        let mut changed = false;
        if holds {
            let next = ((self.desk.mouse[0] / u - at[0]) / wide).clamp(0.0, 1.0);
            changed = next != *part;
            *part = next;
            self.has_moved |= changed;
        }
        if self.desk.is_let_go() {
            self.settled = std::mem::take(&mut self.has_moved);
            if self.settled {
                self.say(HudSound::MenuClick);
            }
        }
        const THICK: f32 = 6.0;
        let (from, round) = ([at[0], at[1] - THICK / 2.0], THICK / 2.0);
        let (back, full) = (self.shade(bone(0.16)), self.shade(accent(1.0)));
        let long = wide * part.clamp(0.0, 1.0);
        self.art.soft_panel(from, [wide, THICK], round, back);
        (self.art).soft_panel(from, [long.max(THICK), THICK], round, full);
        let r = 10.0 + 1.5 * self.warm() + 1.5 * self.held();
        let c = self.shade(bone(1.0));
        self.art.disc([at[0] + long, at[1]], r, c);
        changed
    }

    /// The box with the value: a click lets one write it.
    fn number(&mut self, at: At, size: At, v: &mut f32, s: &Span) -> bool {
        let id = self.desk.id("number");
        if self.typed != id {
            let (hover, press) = (HudSound::SubtabHover, HudSound::MenuClick);
            if self.zone_with("box", at, size, Some(hover), Some(press)) {
                self.typed = id;
                self.opens = true;
                self.written = written(*v, s.decimals);
            }
            let over = self.over();
            self.field(at, size, over, false);
            let shown = match s.zero {
                Some(z) if *v == 0.0 => z.into(),
                _ => written(*v, s.decimals) + s.unit,
            };
            let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
            let c = self.shade(bone(1.0));
            self.middle(Face::Medium, TEXT, middle, &shown, c);
            return false;
        }
        self.field(at, size, false, true);
        let u = self.art.unit();
        let font = self.art.font(Face::Medium);
        let tall = (self.art.letter_height(Face::Medium, TEXT) * u + 0.5).floor();
        let wide = self.art.list.fonts.measure(font, tall, &self.written)[0];
        let (p, all) = (self.pixels(at), self.pixels(size));
        let pad = ((all[1] - tall) / 2.0).max(0.0);
        let text = self.desk.id("##value");
        let first = std::mem::take(&mut self.opens);
        if first {
            self.desk.wants = text;
        }
        let look = Field {
            font,
            size: tall,
            place: [p[0], p[1], p[0] + all[0], p[1] + tall + 2.0 * pad],
            inside: [((all[0] - wide) / 2.0).max(6.0), pad],
            hint: "",
            most: 32,
            number: true,
            selects_all: true,
            to_end: false,
        };
        let mut now = std::mem::take(&mut self.written);
        self.write_in(text, &mut now, &look);
        self.written = now;
        if self.desk.is_let_go() || !first && !self.desk.is_held() {
            self.typed = 0;
            let n = number_in(&self.written).map(|n| n.clamp(s.least, s.most));
            if let Some(n) = n.filter(|n| n != v) {
                *v = n;
                self.settled = true;
                return true;
            }
        }
        false
    }

    /// A track and its number. `at`: its left, at half its height. `wide`: of the track and of the box.
    pub fn slide(
        &mut self,
        name: &str,
        at: At,
        (wide, size): (f32, f32),
        v: &mut f32,
        s: &Span,
    ) -> bool {
        self.desk.push(name);
        let mut part = (*v - s.least) / (s.most - s.least);
        let step = 10f32.powf(s.decimals as f32);
        let tall = self.high();
        let mut changed = self.track(at, wide, &mut part);
        if changed {
            let next = ((s.least + part * (s.most - s.least)) * step).round() / step;
            changed = next != *v;
            *v = next;
        }
        let x = at[0] + wide + if self.slim { 14.0 } else { 30.0 };
        changed |= self.number([x, at[1] - tall / 2.0], [size, tall], v, s);
        self.desk.pop();
        changed
    }

    pub fn slider(&mut self, name: &str, v: &mut f32, s: &Span, hint: Option<&str>) -> bool {
        let r = self.row(name, hint);
        let half = r.y + r.tall / 2.0;
        let (from, sizes) = if self.slim {
            (216.0, (114.0, 88.0))
        } else {
            (580.0, (350.0, 200.0))
        };
        self.slide(name, [self.edge() - from, half], sizes, v, s)
    }

    pub fn slider_whole(&mut self, name: &str, v: &mut i32, s: &Span, hint: Option<&str>) -> bool {
        let mut f = *v as f32;
        if !self.slider(name, &mut f, s, hint) {
            return false;
        }
        *v = f.round() as i32;
        true
    }

    /// A number with a button at each side. `step`: what each one adds.
    pub fn stepper(
        &mut self,
        name: &str,
        v: &mut f32,
        step: f32,
        s: &Span,
        hint: Option<&str>,
    ) -> bool {
        let r = self.row(name, hint);
        let tall = self.high();
        let size = if self.slim { 144.0 } else { 200.0 };
        let y = r.y + (r.tall - tall) / 2.0;
        let x = self.edge() - size - 2.0 * (tall + 4.0);
        self.desk.push(name);
        let before = *v;
        self.desk.repeat = true;
        if self.button("-", [x, y], [tall, tall]) {
            *v = s.least.max(*v - step);
        }
        if self.button("+", [self.edge() - tall, y], [tall, tall]) {
            *v = s.most.min(*v + step);
        }
        self.desk.repeat = false;
        let s = Span { zero: None, ..*s };
        self.number([x + tall + 4.0, y], [size, tall], v, &s);
        self.desk.pop();
        *v != before
    }

    /// A row of them. `off`: bits of the ones that cannot be pressed.
    pub fn buttons(&mut self, names: &[&str], hints: &[Option<&str>], off: u32) -> Option<usize> {
        const GAP: f32 = 6.0;
        let n = names.len() as f32;
        let y = self.area_top() + self.y;
        let tall = if self.slim { 36.0 } else { 46.0 };
        let wide = (self.wide - GAP * (n - 1.0)) / n;
        self.y += tall + 6.0;
        let mut pressed = None;
        for (k, name) in names.iter().enumerate() {
            let at = [self.left + k as f32 * (wide + GAP), y];
            let on = off >> k & 1 == 0;
            let click = HudSound::MenuClick;
            if self.button_with(name, at, [wide, tall], Look::Plain, on, click) {
                pressed = Some(k);
            }
            if let Some(h) = hints.get(k).copied().flatten() {
                self.tip(h);
            }
        }
        pressed
    }

    /// `colors`: 0xRRGGBB, a sample next to each option.
    pub fn dropdown<T: AsRef<str>>(
        &mut self,
        name: &str,
        current: &mut usize,
        options: &[T],
        hint: Option<&str>,
        colors: &[u32],
    ) -> bool {
        let r = self.row(name, hint);
        let size = [if self.slim { 220.0 } else { 420.0 }, self.high()];
        let at = [self.edge() - size[0], r.y + (r.tall - size[1]) / 2.0];
        self.choice(name, (at, size), current, options, colors)
    }

    fn option(&mut self, text: &str, color: Option<u32>, at: At, tall: f32, c: HudColor) {
        let mut x = at[0] + 14.0;
        if let Some(rgb) = color {
            let sample = hex(rgb, self.dim);
            self.art.disc([x + 9.0, at[1] + tall / 2.0], 9.0, sample);
            x += 28.0;
        }
        let t = self.measure_text(Face::Medium, TEXT, text);
        let p = [x, at[1] + tall / 2.0 - t[1] / 2.0];
        self.art.text(Face::Medium, TEXT, p, text, c);
    }

    /// The list of a dropdown, anywhere.
    pub fn choice<T: AsRef<str>>(
        &mut self,
        name: &str,
        (at, size): (At, At),
        current: &mut usize,
        options: &[T],
        colors: &[u32],
    ) -> bool {
        const EACH: f32 = 40.0;
        self.desk.push(name);
        let mut changed = false;
        let (hover, press) = (HudSound::MenuHover, HudSound::ListOpen);
        if self.zone_with("open", at, size, Some(hover), Some(press)) {
            self.open_popup("options", false);
        }
        let over = self.over();
        self.field(at, size, over, false);
        let c = self.shade(bone(1.0));
        if let Some(o) = options.get(*current) {
            let sample = colors.get(*current).copied();
            self.option(o.as_ref(), sample, at, size[1], c);
        }
        let tip = [at[0] + size[0] - 14.0, at[1] + size[1] / 2.0 + 3.0];
        let p = [
            [tip[0] - 5.0, tip[1] - 4.0],
            [tip[0] + 5.0, tip[1] - 4.0],
            tip,
        ];
        let p = p.map(|q| self.pixels(q));
        self.art.list.convex(&p, c.packed(), false);

        let n = options.len() as f32;
        let tall = (EACH * n).min(EACH * 9.0);
        let below = at[1] + size[1] + 2.0;
        let y = if below + tall > 1070.0 {
            at[1] - tall - 2.0
        } else {
            below
        };
        if self.begin_popup("options", [at[0], y], [size[0], tall]) {
            let u = self.art.unit();
            self.back_of_popup();
            let top = y - self.desk.scrolled() / u;
            for (k, o) in options.iter().enumerate() {
                let p = [at[0], top + EACH * k as f32];
                self.desk.push_number(k as u64);
                let (hover, press) = (HudSound::SubtabHover, HudSound::MenuClick);
                if self.zone_with("option", p, [size[0], EACH], Some(hover), Some(press)) {
                    changed = k != *current;
                    *current = k;
                    self.desk.close_popup();
                }
                self.desk.pop();
                let cold = if k == *current { 0.1 } else { 0.0 };
                let fill = bone(self.warm_between(cold, 0.18));
                let (at, room) = (p.map(|v| v + 3.0), [size[0] - 6.0, EACH - 6.0]);
                self.art.soft_panel(at, room, 7.0, fill);
                let sample = colors.get(k).copied();
                self.option(o.as_ref(), sample, p, EACH, bone(1.0));
            }
            self.desk.content(EACH * n * u);
            if self.desk.appears() {
                let to = EACH * (*current as f32 - 4.0).max(0.0) * u;
                self.desk.scroll_to(to);
            }
            if self.desk.key_again(key::ESCAPE) {
                self.desk.close_popup();
            }
            // it unrolls from the box
            let t = ((self.desk.time - self.list_since) as f32 / 0.1).clamp(0.0, 1.0);
            let from = if y < at[1] { at[1] } else { at[1] + size[1] };
            self.end_popup(t, Some(from * u));
        }
        self.desk.pop();
        self.settled = changed;
        changed
    }

    fn back_of_popup(&mut self) {
        let c = self.desk.clip();
        let (fill, round) = (hex(0x2B_2724, 1.0).packed(), SOFT * self.art.unit());
        (self.art.list).round_rect([c[0], c[1]], [c[2], c[3]], fill, round);
    }

    pub fn text_row(
        &mut self,
        name: &str,
        text: &mut String,
        most: usize,
        empty: &str,
        hint: Option<&str>,
    ) -> bool {
        let r = self.row(name, hint);
        self.desk.push(name);
        let wide = if self.slim { self.wide - 80.0 } else { 580.0 };
        let tall = self.high();
        let at = [self.edge() - wide, r.y + (r.tall - tall) / 2.0];
        let changed = self.typing(text, most, empty, (at, [wide, tall]), TEXT, false);
        self.desk.pop();
        changed
    }

    /// 0xRRGGBBAA, written as in the web; the sample opens a picker.
    pub fn color(&mut self, name: &str, c: &mut u32) -> bool {
        let r = self.row(name, None);
        self.desk.push(name);
        let at = [
            self.left + self.wide - RIGHT - 200.0,
            r.y + r.tall / 2.0 - 20.0,
        ];
        let (sample, size) = ([at[0] - 46.0, at[1]], [36.0, 40.0]);
        if self.zone("sample", sample, size) {
            self.desk.open_popup("picker", false);
            self.hue = -1.0;
        }
        let edge = self.shade(bone(if self.over() { 0.9 } else { 0.5 }));
        (self.art).soft_panel(sample, size, SOFT, hex(*c >> 8, self.dim));
        self.border(sample, size, edge);
        let mut code = format!("#{:06X}", *c >> 8);
        let mut changed = false;
        if self.typing(&mut code, 16, "", (at, [200.0, 40.0]), TEXT, false) {
            let digits = code.strip_prefix('#').unwrap_or(&code);
            if digits.len() == 6
                && digits.bytes().all(|b| b.is_ascii_hexdigit())
                && let Ok(rgb) = u32::from_str_radix(digits, 16)
            {
                *c = rgb << 8 | 255;
                changed = true;
            }
        }
        changed |= self.picker([sample[0], at[1] + 46.0], c);
        self.desk.pop();
        changed
    }

    /// The square goes from gray to the color and from it to black; the bar next to it has the hues.
    fn picker(&mut self, mut at: At, rgba: &mut u32) -> bool {
        const IN: f32 = 14.0;
        const SQUARE: f32 = 220.0;
        const BAR: f32 = 24.0;
        let size = [3.0 * IN + SQUARE + BAR, 2.0 * IN + SQUARE];
        if at[1] + size[1] > 1070.0 {
            at[1] -= size[1] + 52.0;
        }
        if !self.begin_popup("picker", at, size) {
            return false;
        }
        self.back_of_popup();
        let u = self.art.unit();
        let part = |k: u32| (*rgba >> k & 255) as f32 / 255.0;
        let [h, mut s, mut v] = hue_of([part(24), part(16), part(8)]);
        let apart = (h - self.hue).abs();
        if self.hue < 0.0 || s > 0.0 && v > 0.0 && apart > 0.01 && apart < 0.99 {
            self.hue = h;
        }
        let p = [at[0] + IN, at[1] + IN];
        let q = [p[0] + SQUARE + IN, p[1]];
        let mouse = self.desk.mouse.map(|m| m / u);
        let part = |x: f32, from: f32| ((x - from) / SQUARE).clamp(0.0, 1.0);
        let mut changed = false;
        self.zone_with("square", p, [SQUARE, SQUARE], None, None);
        if self.desk.is_held() {
            (s, v) = (part(mouse[0], p[0]), 1.0 - part(mouse[1], p[1]));
            changed = true;
        }
        self.zone_with("hue", q, [BAR, SQUARE], None, None);
        if self.desk.is_held() {
            self.hue = part(mouse[1], q[1]).min(0.999);
            changed = true;
        }
        let all = packed(of_hue(self.hue, 1.0, 1.0));
        let four = |a: At, b: At| [a, [b[0], a[1]], b, [a[0], b[1]]];
        let (a, b) = (self.pixels(p), self.pixels(p.map(|v| v + SQUARE)));
        let list = &mut self.art.list;
        list.blend(four(a, b), [WHITE, all, all, WHITE]);
        list.blend(four(a, b), [CLEAR, CLEAR, BLACK, BLACK]);
        for k in 0..6 {
            let of = |k: i32| packed(of_hue(k as f32 / 6.0, 1.0, 1.0));
            let (top, low) = (of(k), of((k + 1) % 6));
            let y = |k: i32| q[1] + SQUARE * k as f32 / 6.0;
            let (a, b) = ([q[0] * u, y(k) * u], [(q[0] + BAR) * u, y(k + 1) * u]);
            list.blend(four(a, b), [top, top, low, low]);
        }
        let spot = [(p[0] + s * SQUARE) * u, (p[1] + (1.0 - v) * SQUARE) * u];
        list.circle(spot, 7.0 * u, BLACK, 0, 3.5 * u);
        list.circle(spot, 7.0 * u, WHITE, 0, 1.6 * u);
        let mark = [q[0] - 3.0, q[1] + self.hue * SQUARE - 3.0];
        self.border(mark, [BAR + 6.0, 6.0], bone(1.0));
        if changed {
            let c = of_hue(self.hue, s, v).map(|v| (v * 255.0 + 0.5) as u32);
            *rgba = c[0] << 24 | c[1] << 16 | c[2] << 8 | 255;
        }
        if self.desk.key_again(key::ESCAPE) {
            self.desk.close_popup();
        }
        self.end_popup(1.0, None);
        changed
    }

    /// The two keys of something. `listening`: the one that waits for a key.
    pub fn keys(
        &mut self,
        name: &str,
        keys: [&str; 2],
        listening: Option<usize>,
    ) -> Option<KeyClick> {
        let r = self.tall_row(name, None, 58.0);
        self.desk.push(name);
        let mut clicked = None;
        for (k, text) in keys.into_iter().enumerate() {
            let x = self.left + self.wide - RIGHT - 510.0 + k as f32 * 260.0;
            let (at, size) = ([x, r.y + 9.0], [250.0, 40.0]);
            if self.zone(["first", "second"][k], at, size) {
                clicked = Some(KeyClick::Choose(k));
            }
            let over = self.over();
            if over && self.desk.clicked[1] {
                clicked = Some(KeyClick::Clear(k));
            }
            let hears = listening == Some(k);
            self.field(at, size, over, hears);
            let (text, c) = if hears {
                ("Press a key", accent(1.0))
            } else {
                (text, self.shade(bone(1.0)))
            };
            let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
            self.middle(Face::Medium, TEXT, middle, text, c);
        }
        self.desk.pop();
        clicked
    }

    /// Something with its buttons. `off`: bits of the ones that cannot be pressed.
    pub fn actions(
        &mut self,
        name: &str,
        detail: &str,
        buttons: &[&str],
        off: u32,
    ) -> Option<usize> {
        const BUTTON: f32 = 116.0;
        const GAP: f32 = 6.0;
        const TALL: f32 = 56.0;
        let y = self.area_top() + self.y;
        self.y += TALL + 4.0;
        if !self.shows(y, TALL) {
            return None;
        }
        let both = format!("{name}{detail}");
        self.plate([self.left, y], [self.wide, TALL], &both);
        let all = buttons.len() as f32 * (BUTTON + GAP) - GAP;
        let from = self.left + self.wide - RIGHT - all;
        let room = from - self.left - LABEL - 12.0;
        let used = if detail.is_empty() {
            0.0
        } else {
            self.text_wide(Face::Regular, TEXT, detail) + 14.0
        };
        let shown = self.shortened(Face::Regular, TEXT, name, room - used);
        let t = self.measure_text(Face::Regular, TEXT, &shown);
        let half = y + TALL / 2.0 - t[1] / 2.0;
        let at = [self.left + LABEL, half];
        self.art.text(Face::Regular, TEXT, at, &shown, bone(1.0));
        if used > 0.0 {
            let at = [from - used, half];
            self.art.text(Face::Regular, TEXT, at, detail, bone(0.5));
        }
        let mut pressed = None;
        for (k, name) in buttons.iter().enumerate() {
            let at = [from + k as f32 * (BUTTON + GAP), y + 8.0];
            let (on, click) = (off >> k & 1 == 0, HudSound::MenuClick);
            if self.button_with(name, at, [BUTTON, 40.0], Look::Plain, on, click) {
                pressed = Some(k);
            }
        }
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_they_are_written() {
        assert_eq!(written(0.35, 3), "0.35");
        assert_eq!(written(100.0, 0), "100");
        assert_eq!(number_in("0,35"), Some(0.35));
        assert_eq!(number_in(" 12abc"), Some(12.0));
        assert_eq!(number_in("-"), None);
        assert_eq!(number_in(""), None);
    }
}

//! Where everything on a screen goes, for any size of window. In units of the screen, never in pixels.

use super::values::Known;
use super::{Align, Element, Flow, HIGH, Kind, Screen, Stretch, Style, WIDE};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// How big a screen is in its own units in a window of this size, and how many points one unit is.
pub fn field(window: Vec2) -> (Vec2, f32) {
    let scale = (window.x / WIDE).min(window.y / HIGH).max(0.01);
    (window / scale, scale)
}

/// An element in its place. One in a list is there once for each entry.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The place of its element in the screen.
    pub e: usize,
    /// Its id, with "#2" for the copy of the second entry of a list.
    pub key: String,
    pub rect: Rect,
    /// What can be seen of it, inside what scrolls.
    pub clip: Rect,
    pub item: Option<(Value, usize)>,
    /// How far what lies inside goes on below, for what scrolls.
    pub more: f32,
    /// The closest element around it that scrolls.
    pub scrolls: Option<String>,
    /// How solid it is, with everything around it. What can't be pressed is paler, and what lies in it too.
    pub alpha: f32,
}

pub struct Ask<'a> {
    pub known: Known<'a>,
    pub scroll: &'a HashMap<String, f32>,
    /// Shown whatever their conditions say, because they are being worked on.
    pub force: &'a [String],
    /// The size that words take: element, words, and how wide they may be.
    pub measure: &'a dyn Fn(&Element, &str, f32) -> Vec2,
}

struct Work<'a> {
    s: &'a Screen,
    ask: &'a Ask<'a>,
    inside: BTreeMap<&'a str, Vec<usize>>,
    out: Vec<Placed>,
}

pub fn place(s: &Screen, size: Vec2, ask: &Ask) -> Vec<Placed> {
    let mut inside: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, e) in s.elements.iter().enumerate() {
        inside.entry(&e.parent).or_default().push(i);
    }
    let mut w = Work {
        s,
        ask,
        inside,
        out: Vec::with_capacity(s.elements.len()),
    };
    let all = Rect::from_min_size(Pos2::ZERO, size);
    w.free(
        "",
        all,
        all,
        &Around {
            known: ask.known,
            mark: "",
            scrolls: None,
            alpha: 1.0,
        },
    );
    w.out
}

/// What is the same for everything in one container.
#[derive(Clone)]
struct Around<'a> {
    known: Known<'a>,
    /// Added to the keys of everything inside a copy.
    mark: &'a str,
    scrolls: Option<&'a str>,
    alpha: f32,
}

impl<'a> Work<'a> {
    fn shown(&self, e: &Element, k: &Known) -> bool {
        self.ask.force.contains(&e.id) || e.visible && k.holds(&e.only)
    }

    /// How big an element wants to be. 0 where it has no wish.
    fn wish(&self, e: &Element, k: &Known, room: f32) -> Vec2 {
        if e.w > 0.0 && e.h > 0.0 {
            return vec2(e.w, e.h);
        }
        let wide = if e.w > 0.0 {
            e.w
        } else if matches!(e.stretch, Stretch::Width | Stretch::Both) {
            room
        } else {
            0.0
        };
        let words = || {
            if e.text.is_empty() {
                Vec2::ZERO
            } else {
                (self.ask.measure)(
                    e,
                    &k.words(&e.text),
                    if e.wrap && wide > 0.0 {
                        wide
                    } else {
                        f32::INFINITY
                    },
                )
            }
        };
        let usual = match e.kind {
            Kind::Text => words(),
            Kind::Button => {
                let t = words();
                let icon = if e.picture.is_empty() {
                    0.0
                } else {
                    t.y.max(28.0) + 12.0
                };
                vec2(
                    t.x + icon + if e.style == Style::Bare { 0.0 } else { 64.0 },
                    t.y.max(26.0) + if e.style == Style::Bare { 0.0 } else { 34.0 },
                )
            }
            Kind::Picture | Kind::Badge => {
                let side = e.w.max(e.h).max(if e.w + e.h > 0.0 { 0.0 } else { 64.0 });
                vec2(side, side)
            }
            Kind::Bar => vec2(360.0, 22.0),
            Kind::Ring => Vec2::splat(e.w.max(e.h).max(if e.w + e.h > 0.0 { 0.0 } else { 96.0 })),
            Kind::Slider | Kind::Switch | Kind::Choice => vec2(640.0, 56.0),
            Kind::Input => vec2(420.0, 60.0),
            Kind::Key if e.does.is_empty() => {
                let t = words();
                vec2(
                    48.0 + if t.x > 0.0 { t.x + 14.0 } else { 0.0 }
                        + (super::paint::key_words(e, k)
                            .chars()
                            .count()
                            .saturating_sub(1) as f32
                            * 11.0),
                    48.0,
                )
            }
            Kind::Key => vec2(640.0, 56.0),
            Kind::Box => self.content(e, k, if wide > 0.0 { wide } else { room }),
        };
        vec2(
            if wide > 0.0 { wide } else { usual.x },
            if e.h > 0.0 { e.h } else { usual.y },
        )
    }

    /// The entries that the inside of a container is made for: once as it is, or once for each of a list.
    fn copies(&self, e: &Element, k: &Known<'a>) -> Vec<Option<(&'a Value, usize)>> {
        if e.each.is_empty() {
            return vec![k.item];
        }
        let list = k.list(&e.each);
        (0..list.len().max(e.least as usize))
            .map(|i| Some((list.get(i).unwrap_or(&Value::Null), i + 1)))
            .collect()
    }

    /// How much room what lies in a container needs, with the space around it.
    fn content(&self, e: &Element, k: &Known, room: f32) -> Vec2 {
        let (gap, pad) = (e.gap.unwrap_or(0.0), e.pad.unwrap_or(0.0));
        let none = vec![];
        let kids = self.inside.get(e.id.as_str()).unwrap_or(&none);
        let inner = (room - 2.0 * pad).max(0.0);
        let mut sizes = vec![];
        for item in self.copies(e, &Known { ..*k }) {
            let k = Known { item, ..*k };
            for i in kids {
                let c = &self.s.elements[*i];
                if self.shown(c, &k) {
                    let w = self.wish(c, &k, inner);
                    sizes.push(if e.flow == Flow::Free {
                        w + vec2(c.x.abs(), c.y.abs())
                    } else {
                        w
                    });
                }
            }
        }
        let most = sizes.iter().fold(Vec2::ZERO, |a, b| a.max(*b));
        let gaps = gap * sizes.len().saturating_sub(1) as f32;
        let all = match e.flow {
            Flow::Free => most,
            Flow::Column => vec2(most.x, sizes.iter().map(|s| s.y).sum::<f32>() + gaps),
            Flow::Row => vec2(sizes.iter().map(|s| s.x).sum::<f32>() + gaps, most.y),
            Flow::Grid => {
                let columns = self.columns(e, most.x, inner).min(sizes.len().max(1));
                let rows = sizes.len().div_ceil(columns);
                vec2(
                    columns as f32 * (most.x + gap) - gap,
                    rows as f32 * (most.y + gap) - gap,
                )
            }
        };
        all.max(Vec2::ZERO) + Vec2::splat(pad * 2.0)
    }

    fn columns(&self, e: &Element, cell: f32, inner: f32) -> usize {
        let gap = e.gap.unwrap_or(0.0);
        if e.columns > 0 {
            e.columns as usize
        } else {
            (((inner + gap) / (cell + gap).max(1.0)) as usize).clamp(1, 64)
        }
    }

    /// Put an element in this place, and then what lies in it.
    fn put(&mut self, i: usize, rect: Rect, clip: Rect, around: &Around) {
        let e = &self.s.elements[i];
        let at = self.out.len();
        let alpha = around.alpha
            * e.opacity
            * if around.known.holds(&e.needs) {
                1.0
            } else {
                0.4
            };
        self.out.push(Placed {
            e: i,
            key: format!("{}{}", e.id, around.mark),
            rect,
            clip,
            item: around.known.item.map(|(v, n)| (v.clone(), n)),
            more: 0.0,
            scrolls: around.scrolls.map(String::from),
            alpha,
        });
        if !self.inside.contains_key(e.id.as_str()) {
            return;
        }
        let key = self.out[at].key.clone();
        let mut around = Around {
            alpha,
            ..around.clone()
        };
        let (mut room, mut clip) = (rect, clip);
        if e.scroll {
            clip = clip.intersect(rect);
            let content = self.content(e, &around.known, rect.width());
            let more = (content.y - rect.height()).max(0.0);
            self.out[at].more = more;
            let moved = self
                .ask
                .scroll
                .get(&key)
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, more);
            room = Rect::from_min_size(
                rect.min - vec2(0.0, moved),
                vec2(rect.width(), rect.height() + more),
            );
            around.scrolls = Some(&key);
        }
        self.fill(i, room, clip, &around);
    }

    fn fill(&mut self, i: usize, room: Rect, clip: Rect, around: &Around) {
        let e = &self.s.elements[i];
        let list = if e.each.is_empty() {
            vec![]
        } else {
            around.known.list(&e.each).to_vec()
        };
        let copies: Vec<(Option<(Value, usize)>, String)> = if e.each.is_empty() {
            vec![(
                around.known.item.map(|(v, n)| (v.clone(), n)),
                around.mark.to_string(),
            )]
        } else {
            (0..list.len().max(e.least as usize))
                .map(|i| {
                    (
                        Some((list.get(i).cloned().unwrap_or(Value::Null), i + 1)),
                        format!("{}#{}", around.mark, i + 1),
                    )
                })
                .collect()
        };
        if e.flow == Flow::Free {
            for (item, mark) in &copies {
                let known = Known {
                    item: item.as_ref().map(|(v, n)| (v, *n)),
                    ..around.known
                };
                self.free(
                    &e.id,
                    room,
                    clip,
                    &Around {
                        known,
                        mark,
                        ..around.clone()
                    },
                );
            }
            return;
        }
        let (gap, pad) = (e.gap.unwrap_or(0.0), e.pad.unwrap_or(0.0));
        let inner = room.shrink(pad.min(room.width() * 0.5).min(room.height() * 0.5));
        let kids = self.inside[e.id.as_str()].clone();
        let mut all = vec![];
        for (item, mark) in &copies {
            let known = Known {
                item: item.as_ref().map(|(v, n)| (v, *n)),
                ..around.known
            };
            for c in &kids {
                if self.shown(&self.s.elements[*c], &known) {
                    all.push((
                        *c,
                        self.wish(&self.s.elements[*c], &known, inner.width()),
                        Around {
                            known,
                            mark,
                            ..around.clone()
                        },
                    ));
                }
            }
        }
        let most = all.iter().fold(Vec2::ZERO, |a, b| a.max(b.1));
        // What is left over at the end of a row or column.
        let side = |align: Option<Align>, free: f32| match align.unwrap_or(Align::Left) {
            Align::Left => 0.0,
            Align::Center => free.max(0.0) * 0.5,
            Align::Right => free.max(0.0),
        };
        if e.flow == Flow::Grid {
            let columns = self.columns(e, most.x, inner.width());
            let wide = columns as f32 * (most.x + gap) - gap;
            let from = inner.min + vec2(side(e.align, inner.width() - wide), 0.0);
            for (n, (c, size, a)) in all.iter().enumerate() {
                let cell = Rect::from_min_size(
                    from + vec2(
                        (n % columns) as f32 * (most.x + gap),
                        (n / columns) as f32 * (most.y + gap),
                    ),
                    most,
                );
                self.put(*c, Rect::from_center_size(cell.center(), *size), clip, a);
            }
            return;
        }
        let column = e.flow == Flow::Column;
        let long = |v: Vec2| if column { v.y } else { v.x };
        let grows = |c: &Element| {
            matches!(
                (column, c.stretch),
                (_, Stretch::Both) | (true, Stretch::Height) | (false, Stretch::Width)
            )
        };
        let used: f32 = all
            .iter()
            .map(|(c, s, _)| {
                if grows(&self.s.elements[*c]) {
                    0.0
                } else {
                    long(*s)
                }
            })
            .sum::<f32>()
            + gap * all.len().saturating_sub(1) as f32;
        let growing = all
            .iter()
            .filter(|(c, ..)| grows(&self.s.elements[*c]))
            .count();
        let left = (long(inner.size()) - used).max(0.0);
        let mut at = if growing == 0 {
            side(e.align, left)
        } else {
            0.0
        };
        for (c, size, a) in &all {
            let c_e = &self.s.elements[*c];
            let main = if grows(c_e) {
                left / growing as f32
            } else {
                long(*size)
            };
            let (sx, sy) = c_e.at.sides();
            let (r, moved) = if column {
                let full = matches!(c_e.stretch, Stretch::Width | Stretch::Both)
                    || c_e.w == 0.0
                        && !matches!(
                            c_e.kind,
                            Kind::Text | Kind::Picture | Kind::Badge | Kind::Ring
                        )
                        && !(c_e.kind == Kind::Key && c_e.does.is_empty())
                        && !(c_e.kind == Kind::Box && sx >= 0);
                let w = if full { inner.width() } else { size.x };
                let x = (inner.width() - w) * 0.5 * (sx + 1) as f32;
                (
                    Rect::from_min_size(inner.min + vec2(x, at), vec2(w, main)),
                    vec2(c_e.x, c_e.y),
                )
            } else {
                let h = if matches!(c_e.stretch, Stretch::Height | Stretch::Both) {
                    inner.height()
                } else {
                    size.y
                };
                let y = (inner.height() - h) * 0.5 * (sy + 1) as f32;
                (
                    Rect::from_min_size(inner.min + vec2(at, y), vec2(main, h)),
                    vec2(c_e.x, c_e.y),
                )
            };
            self.put(*c, r.translate(moved), clip, a);
            at += main + gap;
        }
    }

    /// Everything in a container that isn't in a row, held by its own corner or edge.
    fn free(&mut self, parent: &str, room: Rect, clip: Rect, around: &Around) {
        let Some(kids) = self.inside.get(parent).cloned() else {
            return;
        };
        for i in kids {
            let e = &self.s.elements[i];
            if self.shown(e, &around.known) {
                let size = self.wish(e, &around.known, (room.width() - 2.0 * e.x).max(0.0));
                self.put(i, held(e, size, room), clip, around);
            }
        }
    }
}

/// Where an element goes that keeps its distance to a corner, an edge or the middle.
pub fn held(e: &Element, size: Vec2, room: Rect) -> Rect {
    let one = |side: i8, off: f32, size: f32, from: f32, to: f32, whole: bool| {
        if whole {
            return (from + off, (to - from - 2.0 * off).max(0.0));
        }
        let at = match side {
            -1 => from + off,
            0 => (from + to - size) * 0.5 + off,
            // Inwards, so that a bigger number always means further from the edge.
            _ => to - size - off,
        };
        (at, size)
    };
    let (sx, sy) = e.at.sides();
    let (x, w) = one(
        sx,
        e.x,
        size.x,
        room.left(),
        room.right(),
        matches!(e.stretch, Stretch::Width | Stretch::Both),
    );
    let (y, h) = one(
        sy,
        e.y,
        size.y,
        room.top(),
        room.bottom(),
        matches!(e.stretch, Stretch::Height | Stretch::Both),
    );
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::read;
    use serde_json::json;

    fn placed(screen: Value, values: Value, size: Vec2) -> HashMap<String, Rect> {
        let s = read(&screen).unwrap();
        let (values, none, keys, scroll) = (
            serde_json::from_value(values).unwrap(),
            BTreeMap::new(),
            BTreeMap::new(),
            HashMap::from([("bag".to_string(), 1.0e9)]),
        );
        let ask = Ask {
            known: Known {
                values: &values,
                settings: &none,
                keys: &keys,
                item: None,
            },
            scroll: &scroll,
            force: &[],
            measure: &|e, t, _| vec2(t.len() as f32 * 10.0, e.size.unwrap_or(30.0)),
        };
        place(&s, size, &ask)
            .into_iter()
            .map(|p| (p.key, p.rect))
            .collect()
    }
    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    #[test]
    fn corners_hold_in_every_window() {
        let s = json!({ "elements": [
            { "id": "a", "kind": "box", "x": 40, "y": 30, "w": 100, "h": 50 },
            { "id": "b", "kind": "box", "at": "bottom_right", "x": 40, "y": 30, "w": 100, "h": 50 },
            { "id": "c", "kind": "box", "at": "center", "y": -20, "w": 100, "h": 50 },
            { "id": "d", "kind": "box", "at": "bottom", "stretch": "width", "x": 10, "h": 60 },
            { "id": "in", "kind": "text", "in": "b", "text": "1234", "at": "right", "x": 5 },
        ] });
        for (w, h) in [(1920.0, 1080.0), (2580.0, 1080.0), (1920.0, 1440.0)] {
            let p = placed(s.clone(), json!({}), vec2(w, h));
            assert_eq!(p["a"], r(40.0, 30.0, 100.0, 50.0));
            assert_eq!(p["b"], r(w - 140.0, h - 80.0, 100.0, 50.0));
            assert_eq!(p["c"], r(w / 2.0 - 50.0, h / 2.0 - 45.0, 100.0, 50.0));
            assert_eq!(p["d"], r(10.0, h - 60.0, w - 20.0, 60.0));
            assert_eq!(p["in"], r(w - 85.0, h - 70.0, 40.0, 30.0));
        }
        assert_eq!(field(vec2(3840.0, 2160.0)), (vec2(1920.0, 1080.0), 2.0));
        assert_eq!(field(vec2(800.0, 1080.0)).0.x, WIDE);
    }

    #[test]
    fn rows_columns_and_lists() {
        let s = json!({ "elements": [
            { "id": "list", "kind": "box", "w": 200, "flow": "column", "gap": 10, "pad": 20 },
            { "id": "a", "kind": "button", "in": "list", "h": 40, "text": "x" },
            { "id": "gone", "kind": "button", "in": "list", "h": 40, "if": "never" },
            { "id": "b", "kind": "text", "in": "list", "at": "top_right", "text": "1234" },
            { "id": "bag", "kind": "box", "x": 300, "w": 230, "h": 100, "flow": "grid", "columns": 2, "gap": 10, "pad": 10, "scroll": true, "each": "items", "least": 5 },
            { "id": "slot", "kind": "box", "in": "bag", "w": 100, "h": 50 },
            { "id": "count", "kind": "text", "in": "slot", "text": "{n}", "if": "item" },
            { "id": "row", "kind": "box", "y": 500, "w": 300, "h": 40, "flow": "row", "gap": 5 },
            { "id": "r1", "kind": "picture", "in": "row", "w": 40 },
            { "id": "r2", "kind": "box", "in": "row", "stretch": "width", "h": 20, "at": "left" },
            { "id": "r3", "kind": "picture", "in": "row", "w": 30, "at": "bottom" },
        ] });
        let p = placed(
            s,
            json!({ "items": [{ "n": 7 }, { "n": 12345 }] }),
            vec2(1920.0, 1080.0),
        );
        assert_eq!(
            p["list"],
            r(0.0, 0.0, 200.0, 20.0 + 40.0 + 10.0 + 30.0 + 20.0)
        );
        assert_eq!(p["a"], r(20.0, 20.0, 160.0, 40.0));
        assert_eq!(p["b"], r(140.0, 70.0, 40.0, 30.0));
        assert!(!p.contains_key("gone"));
        // Scrolled to the very end: three rows of 50, with 10 between and around.
        assert_eq!(p["slot#5"].bottom(), 90.0);
        assert_eq!(p["slot#1"].min, pos2(310.0, 10.0 - 90.0));
        assert!(p.contains_key("count#2") && !p.contains_key("count#3"));
        assert_eq!(p["r1"], r(0.0, 500.0, 40.0, 40.0));
        assert_eq!(p["r2"], r(45.0, 510.0, 220.0, 20.0));
        assert_eq!(p["r3"], r(270.0, 510.0, 30.0, 30.0));
    }
}

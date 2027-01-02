//! The bar with all tools, the top of the window, and how both move when the homepage comes or goes.

use super::*;
use crate::look::{glide, mix};

/// How far apart things stand.
pub(super) const GAP: f32 = 20.0;
/// How long everything takes to move, in seconds.
const LONG: f32 = 0.82;

/// The three layouts. Watching AI work looks like a page of an editor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Spot {
    #[default]
    Home,
    Make,
    Desk,
}

/// A large picture: that of a theme, or of a scene as it was left.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shown {
    Nothing,
    Theme(&'static str),
    Scene(PathBuf, String),
}

/// Where everything is that moves, and where it came from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moves {
    pub spot: Spot,
    before: Spot,
    since: f64,
    /// Seconds since then.
    gone: f32,
    from: Places,
    now: Places,
}

#[derive(Clone, Copy, Debug)]
struct Places {
    /// 0 is the bar below the homepage, 1 the one at the left side.
    across: f32,
    up: f32,
    hero: Rect,
    card: Rect,
}

impl Default for Moves {
    fn default() -> Self {
        let p = Places { across: 0.0, up: 0.0, hero: Rect::ZERO, card: Rect::ZERO };
        Self { spot: Spot::Home, before: Spot::Home, since: -10.0, gone: 10.0, from: p, now: p }
    }
}

/// What moves, for one frame.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub spot: Spot,
    pub across: f32,
    pub up: f32,
    pub hero: Rect,
    pub card: Rect,
    before: Spot,
    gone: f32,
}

impl Frame {
    /// How much of a layout can be seen, from 0 to 1. The old one goes first.
    pub fn seen(&self, s: Spot) -> f32 {
        if s == self.spot && s == self.before {
            1.0
        } else if s == self.spot {
            ((self.gone - 0.36) / 0.38).clamp(0.0, 1.0)
        } else if s == self.before {
            1.0 - (self.gone / 0.26).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
    /// The same for something that comes a little later than the one before it. It also says how far it has to go still.
    pub fn come(&self, s: Spot, after: f32) -> (f32, f32) {
        let late = Self { gone: self.gone - after, ..*self };
        let way = if s == self.spot && s == self.before { 1.0 } else if s == self.spot { glide((late.gone - 0.1) / 0.64) } else { 1.0 - glide(self.gone / 0.5) };
        (if s == self.spot { late.seen(s) } else { self.seen(s) }, 1.0 - way)
    }
    /// Where the orange light is.
    pub fn light(&self, all: Rect) -> Pos2 {
        let (low, side) = (pos2(all.center().x, all.bottom() - 20.0), pos2(all.right(), all.top() + all.height() * 0.46));
        low.lerp(side, (self.across + self.up) * 0.5)
    }
}

/// The place for an editor.
pub(super) fn body(all: Rect) -> Rect {
    Rect::from_min_max(pos2(all.left() + RAIL + GAP, all.top() + 80.0), pos2(all.right() - GAP, all.bottom() - GAP))
}

/// The picture and the card beside or on it, for each layout.
fn places(s: Spot, all: Rect) -> (Rect, Rect) {
    match s {
        Spot::Home => {
            let side = 440.0 + (all.width() - SIZE.x) * 0.25;
            let (top, bottom) = (all.top() + 104.0, all.bottom() - 460.0);
            let split = all.right() - 44.0 - side;
            (Rect::from_min_max(pos2(all.left() + 44.0, top), pos2(split - GAP, bottom)), Rect::from_min_max(pos2(split, top), pos2(all.right() - 44.0, bottom)))
        }
        Spot::Make => {
            let hero = Rect::from_min_max(pos2(all.left() + RAIL + 34.0, all.top() + 100.0), pos2(all.right() - 34.0, all.bottom() - 428.0));
            (hero, Rect::from_center_size(pos2(hero.center().x, hero.bottom() + 27.0), vec2(820.0, 204.0)))
        }
        Spot::Desk => {
            let b = body(all);
            (b, Rect::from_center_size(pos2(b.center().x, b.bottom() - 240.0), vec2(760.0, 190.0)))
        }
    }
}

/// The same for what stands below them on the homepage.
pub(super) fn home_places(all: Rect) -> (Rect, Rect) {
    places(Spot::Home, all)
}

fn between(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

impl Home {
    /// Where everything stands now. `still` leaves out the way there, for the first picture.
    pub(super) fn step(&mut self, ui: &Ui, all: Rect, time: f64, still: bool) -> Frame {
        let spot = if self.desk.is_some() || self.watching { Spot::Desk } else if self.making { Spot::Make } else { Spot::Home };
        let m = &mut self.moves;
        if spot != m.spot {
            (m.before, m.spot, m.since, m.from) = (m.spot, spot, time, m.now);
        }
        if still {
            (m.before, m.since) = (spot, -10.0);
        }
        m.gone = (time - m.since) as f32;
        let (hero, card) = places(spot, all);
        if m.gone >= LONG {
            m.before = spot;
            let side = (spot != Spot::Home) as u8 as f32;
            m.now = Places { across: side, up: side, hero, card };
        } else {
            // First along the edge, then up or down it, so that the tools never cross the middle of the page.
            let (first, second) = (glide(m.gone / 0.56), glide((m.gone - 0.2) / 0.6));
            let to = (spot != Spot::Home) as u8 as f32;
            let (across, up) = if spot == Spot::Home { (second, first) } else { (first, second) };
            let large = glide(m.gone / 0.78);
            m.now = Places {
                across: egui::lerp(m.from.across..=to, across),
                up: egui::lerp(m.from.up..=to, up),
                hero: between(m.from.hero, hero, large),
                card: between(m.from.card, card, large),
            };
            ui.ctx().request_repaint();
        }
        let n = m.now;
        Frame { spot, across: n.across, up: n.up, hero: n.hero, card: n.card, before: m.before, gone: m.gone }
    }

    /// The bar, the tools on it, and the plus.
    pub(super) fn bar(&mut self, ui: &mut Ui, all: Rect, m: &Frame, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let (x, y) = (all.center().x, all.bottom());
        let at = |low: Pos2, side: Pos2| pos2(egui::lerp(low.x..=side.x, m.across), egui::lerp(low.y..=side.y, m.up));
        let low = Rect::from_min_size(pos2(x - 550.0, y - 114.0), vec2(1100.0, 92.0));
        let r = Rect::from_min_size(
            at(low.min, all.min),
            vec2(egui::lerp(low.width()..=RAIL, m.across), egui::lerp(low.height()..=all.height(), m.up)),
        );
        let corner = 46.0 * (1.0 - m.up) * (1.0 - m.across * 0.5);
        if m.up < 1.0 {
            look::shadow(&p, &c, r, corner, 24, 60, 0.15 * (1.0 - m.up));
        }
        p.rect_filled(r, look::round(corner), c.panel);
        // Presses on it are not for the page behind it.
        ui.interact(r, ui.scope_id().with("bar"), Sense::click());

        // The names would run into each other on the way.
        let moving = (m.across * (1.0 - m.across)).max(m.up * (1.0 - m.up)) * 4.0;
        let named = (1.0 - moving * 2.5).clamp(0.0, 1.0);
        let first = all.top() + 198.0;
        let step = ((all.bottom() - 76.0 - first) / GROUPS.len() as f32).min(70.0);
        for (i, g) in GROUPS.iter().enumerate() {
            let n = i as f32;
            let below = pos2(x + if i < 5 { -484.0 + 92.0 * n } else { 112.0 + 92.0 * (n - 5.0) }, y - 68.0);
            let q = Rect::from_center_size(at(below, pos2(all.left() + RAIL * 0.5, first + (n + 0.5) * step)), vec2(egui::lerp(90.0..=108.0, m.across), step - 8.0));
            let on = self.desk.is_some_and(|d| d.group() == i);
            let a = look::tap(ui, g.name, q);
            p.rect_filled(q, look::round(18.0), if on { c.fill } else { c.fill.gamma_multiply(look::lit(ui, &a)) });
            look::icon(&p, g.icon, pos2(q.center().x, q.center().y - 11.0 * named), 22.0, 1.7, if on { ORANGE } else { c.ink });
            look::text(&p, pos2(q.center().x, q.center().y + 15.0), Align2::CENTER_CENTER, g.name, 14.0, 400.0, c.ink.gamma_multiply(named));
            look::focus(&p, &a, q, 18.0);
            if a.clicked() {
                let last = self.last[i].filter(|d| self.offered(i, *d));
                *wish = Some(Do::Desk(last.unwrap_or(g.desks[0].0)));
            }
        }

        // The settings, and light or dark, which stands at the top of the homepage.
        let on = self.pop == Some(Pop::Settings);
        let here = at(pos2(x + 480.0, y - 68.0), pos2(all.left() + 94.0, y - 42.0));
        let q = Rect::from_center_size(here, vec2(egui::lerp(90.0..=42.0, m.across), egui::lerp(62.0..=42.0, m.up)));
        let a = look::tap(ui, "Settings", q).on_hover_text("Settings");
        p.rect_filled(q, look::round(egui::lerp(18.0..=21.0, m.up)), if on { c.fill } else { c.fill.gamma_multiply(look::lit(ui, &a)) });
        let named = named * (1.0 - m.up);
        look::icon(&p, icon::GEAR, here - vec2(0.0, 11.0 * named), egui::lerp(22.0..=20.0, m.up), 1.7, if on { ORANGE } else { c.ink });
        look::text(&p, here + vec2(0.0, 15.0), Align2::CENTER_CENTER, "Settings", 14.0, 400.0, c.ink.gamma_multiply(named));
        look::focus(&p, &a, q, 18.0);
        if a.clicked() {
            *wish = Some(Do::Pop(Pop::Settings));
        }
        let (words, path) = if c.dark { ("Light colours", icon::SUN) } else { ("Dark colours", icon::MOON) };
        let high = pos2(self.moon.unwrap_or(all.right() - 360.0), all.top() + 56.0);
        if look::round_button(ui, &c, words, at(high, pos2(all.left() + 42.0, y - 42.0)), 42.0, path, None).on_hover_text(words).clicked() {
            self.settings.light = if c.dark { Light::Light } else { Light::Dark };
            self.keep();
        }

        // Our R at the left is the way home.
        if m.up > 0.02 {
            let here = pos2(all.left() + RAIL * 0.5, all.top() + 46.0);
            let q = Rect::from_center_size(here, vec2(64.0, 54.0));
            let a = look::tap(ui, "Homepage", q).on_hover_text("Homepage");
            p.rect_filled(q, look::round(18.0), c.fill.gamma_multiply(look::lit(ui, &a) * m.up));
            for (path, color) in [(look::SMALL_BODY, c.ink), (look::SMALL_CUT, ORANGE)] {
                look::mark_part(&p, path, here, 44.0, color.gamma_multiply((m.up * 2.0 - 1.0).max(0.0)), 0.0);
            }
            look::focus(&p, &a, q, 18.0);
            if a.clicked() {
                *wish = Some(Do::Home);
            }
        }

        // The plus.
        let here = at(pos2(x, y - 78.0), pos2(all.left() + RAIL * 0.5, all.top() + 136.0));
        let size = egui::lerp(44.0..=38.0, m.across);
        look::glow(&p, here, size * 2.05, ORANGE, if c.dark { 0.5 } else { 0.42 });
        p.circle_filled(here, size + 7.0, c.panel);
        look::dashed_ring(&p, here, size + 7.0, Stroke::new(1.5, Color32::from_rgb(0x77, 0x77, 0x7c)));
        let q = Rect::from_center_size(here, Vec2::splat(size * 2.0));
        let a = look::tap(ui, "Create", q).on_hover_text("Create");
        let lit = look::lit(ui, &a);
        p.circle_filled(here, size, mix(c.tile, Color32::from_gray(0x44), lit * 0.5));
        for turn in [0.0, std::f32::consts::FRAC_PI_2] {
            let d = Vec2::angled(turn + lit * std::f32::consts::FRAC_PI_2) * size * 0.27;
            p.line_segment([here - d, here + d], Stroke::new(2.0, HOT));
        }
        look::focus(&p, &a, q, size);
        if a.clicked() {
            *wish = Some(Do::Make);
        }
    }

    /// Whether a page of a group stands in the row above it. That of Unreal is only there when it has something to do.
    fn offered(&self, group: usize, d: Desk) -> bool {
        match d {
            Desk::Unreal => self.desk == Some(d),
            _ => GROUPS[group].desks.iter().any(|o| o.0 == d),
        }
    }

    /// The pages of the open group. Gives back where the editor's own buttons begin.
    pub(super) fn modes(&mut self, ui: &mut Ui, r: Rect, d: Desk, wish: &mut Option<Do>) -> f32 {
        let group = d.group();
        let all: Vec<(Desk, &str)> = GROUPS[group].desks.iter().copied().filter(|o| self.offered(group, o.0)).collect();
        if all.len() < 2 {
            return r.left();
        }
        let names: Vec<&str> = all.iter().map(|o| o.1).collect();
        let at = all.iter().position(|o| o.0 == d).unwrap_or(0);
        let (q, pressed) = self.segments(ui, pos2(r.left(), r.top() + 21.0), &names, at);
        if let Some(i) = pressed {
            *wish = Some(Do::Desk(all[i].0));
        }
        q.right() + 12.0
    }

    /// Names beside each other, of which one is chosen.
    pub(super) fn segments(&self, ui: &Ui, at: Pos2, names: &[&str], on: usize) -> (Rect, Option<usize>) {
        let (p, c) = (ui.painter(), self.colours);
        let (chosen, ink) = if c.dark { (ORANGE, look::EMBER) } else { (c.tile, Color32::WHITE) };
        let all: Vec<_> = names.iter().enumerate().map(|(i, n)| look::galley(p, n, 15.0, 500.0, if i == on { ink } else { c.muted }, f32::INFINITY)).collect();
        let side = if names.len() > 4 { 12.0 } else { 16.0 };
        let width = all.iter().map(|g| g.size().x + side * 2.0).sum::<f32>() + 8.0;
        let r = Rect::from_min_size(at, vec2(width, 42.0));
        p.rect_filled(r, look::round(21.0), c.panel);
        let (mut x, mut pressed) = (r.left() + 4.0, None);
        for (i, g) in all.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(x, r.top() + 4.0), vec2(g.size().x + side * 2.0, 34.0));
            let a = look::tap(ui, names[i], q);
            p.rect_filled(q, look::round(17.0), if i == on { chosen } else { c.fill.gamma_multiply(look::lit(ui, &a)) });
            p.galley(q.center() - g.size() * 0.5, g, c.ink);
            look::focus(p, &a, q, 17.0);
            if a.clicked() {
                pressed = Some(i);
            }
            x = q.right();
        }
        (r, pressed)
    }

    /// Our name, and everything at the top right. Gives back where that begins.
    pub(super) fn top(&mut self, ui: &mut Ui, r: Rect, all: Rect, m: &Frame, asks: &mut Asks, wish: &mut Option<Do>) -> f32 {
        let (p, c) = (ui.painter().clone(), self.colours);
        // Editors need the room, so there it is a little higher.
        let y = r.top() + if self.desk.is_some() { 42.0 } else { 56.0 };
        let mut x = r.right() - if self.desk.is_some() { 14.0 } else { 20.0 };
        for (name, path) in [("Close", icon::CLOSE), ("Larger or smaller", icon::MAXIMISE), ("Minimise", icon::MINIMISE)] {
            if look::round_button(ui, &c, name, pos2(x, y), 34.0, path, None).clicked() {
                match name {
                    "Close" => asks.close = true,
                    "Minimise" => asks.minimise = true,
                    _ => asks.maximise = true,
                }
            }
            x -= 38.0;
        }
        x -= 2.0;
        let float = Palette { fill: c.panel, ..c };
        let mut below = Rect::from_center_size(pos2(x, y), Vec2::splat(42.0));
        if self.claude_known {
            if self.claude.on() {
                let words = if self.desk.is_some() { "Claude" } else { self.claude.words() };
                let g = look::galley(&p, words, 15.0, 400.0, c.muted, f32::INFINITY);
                let q = Rect::from_min_max(pos2(x - g.size().x - 46.0, y - 20.0), pos2(x, y + 20.0));
                let a = look::tap(ui, "Claude", q);
                p.rect_filled(q, look::round(20.0), c.ink.gamma_multiply(0.06 * look::lit(ui, &a)));
                p.circle_filled(pos2(q.left() + 18.0, y), 4.0, if c.dark { Color32::from_rgb(0x3a, 0xc9, 0x7a) } else { look::GREEN });
                p.galley(pos2(q.left() + 30.0, y - g.size().y * 0.5), g, c.muted);
                look::focus(&p, &a, q, 20.0);
                if a.clicked() {
                    (self.claude_card, self.pop) = (!self.claude_card, None);
                }
                below = q;
            } else {
                let words = if self.claude_busy { "Connecting..." } else if self.desk.is_some() { "Connect" } else { "Connect to Claude" };
                let (a, q) = look::pill(ui, &c, pos2(x, y - 21.0), true, 42.0, Kind::Hot, Some(icon::PLUG), words);
                if a.clicked() {
                    *wish = Some(Do::Connect);
                }
                below = q;
            }
            x = below.left() - 8.0;
        }
        // Only while somebody works.
        if let Some(by) = self.at_work() {
            let words = if self.desk.is_some() { "Working".into() } else { format!("{by} is working") };
            let g = look::galley(&p, &words, 15.0, 500.0, c.ink, f32::INFINITY);
            let q = Rect::from_min_max(pos2(x - g.size().x - 62.0, y - 21.0), pos2(x, y + 21.0));
            let a = look::tap(ui, "What AI is doing", q).on_hover_text("See what AI is doing right now");
            p.rect_filled(q, look::round(21.0), look::hover(&c, c.panel, look::lit(ui, &a)));
            let dot = pos2(q.left() + 26.0, y);
            p.circle_stroke(dot, 9.0, Stroke::new(2.5, ORANGE.gamma_multiply(0.25)));
            look::arc(&p, dot, 9.0, (ui.input(|i| i.time) * 0.8).fract() as f32, 0.3, Stroke::new(2.5, ORANGE));
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            p.galley(pos2(q.left() + 44.0, y - g.size().y * 0.5), g, c.ink);
            look::focus(&p, &a, q, 21.0);
            if a.clicked() {
                *wish = Some(Do::Pop(Pop::Work));
            }
            self.under.insert("work", q);
            x = q.left() - 8.0;
        }
        if let Newer::Ready(v) = &self.newer {
            let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, if self.claude.on() { Kind::Hot } else { Kind::Plain }, Some(icon::DOWNLOAD), "Update");
            if a.on_hover_text(format!("Railshot {v} is ready")).clicked() {
                self.put_in(ui, asks);
            }
            x = q.left() - 8.0;
        }
        if m.spot == Spot::Home {
            // Light or dark flies here from the bar.
            self.moon = Some(x - 22.0);
            x -= 48.0;
            if look::round_button(ui, &c, "Find anything", pos2(x - 22.0, y), 42.0, icon::SEARCH, None).on_hover_text("Find anything (Ctrl K)").clicked() {
                *wish = Some(Do::Pop(Pop::Search));
            }
            x -= 48.0;
        } else if self.scene.is_some() {
            let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, Kind::Plain, Some(icon::DOWNLOAD), "Export");
            if a.on_hover_text("Make a program of your game, or a place for Roblox").clicked() {
                *wish = Some(Do::Pop(Pop::Export));
            }
            self.under.insert("export", q);
            let (a, q) = look::pill(ui, &c, pos2(q.left() - 8.0, y - 21.0), true, 42.0, Kind::Main, Some(icon::PLAY), "Play");
            if a.on_hover_text(format!("Play {} (F1)", self.title())).clicked() {
                *wish = Some(Do::Want(Want::Play));
            }
            x = q.left() - 8.0;
        }
        if let Some(d) = self.desk {
            // Without its words where a long row of pages needs the room.
            let (a, q) = if GROUPS[d.group()].desks.len() > 4 {
                let q = Rect::from_min_size(pos2(x - 42.0, y - 21.0), Vec2::splat(42.0));
                (look::round_button(ui, &c, "Ask AI", q.center(), 42.0, icon::SPARK, Some(c.panel)), q)
            } else {
                look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, Kind::Plain, Some(icon::SPARK), "Ask AI")
            };
            if a.on_hover_text("Ask AI: sentences for your AI tool").clicked() {
                (self.asking, self.pop) = (!self.asking, None);
            }
            x = q.left() - 8.0;
            if self.asking {
                self.ask_card(ui, d, pos2(q.right().max(r.left() + 440.0), q.bottom() + 12.0));
            }
            if matches!(GROUPS[d.group()].name, "Assets" | "Motions") {
                let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, Kind::Plain, Some(icon::IMPORT), "Import");
                if a.on_hover_text("Models, games from Unreal Engine, Roblox places and recorded movements").clicked() {
                    *wish = Some(Do::Pop(Pop::Import));
                }
                self.under.insert("import", q);
                x = q.left() - 8.0;
            }
        }
        self.name(ui, all, m, wish);
        if self.claude_card && self.claude_known {
            self.claude_details(ui, pos2(r.right(), below.bottom() + 12.0), wish);
        }
        x
    }

    /// Our name at the top left: large on the homepage, smaller beside the bar, and away where an editor needs the room.
    fn name(&mut self, ui: &Ui, all: Rect, m: &Frame, wish: &mut Option<Do>) {
        let seen = if m.spot == Spot::Desk { m.seen(m.before) * (m.before != Spot::Desk) as u8 as f32 } else if m.before == Spot::Desk { m.seen(m.spot) } else { 1.0 };
        if seen <= 0.0 {
            return;
        }
        let t = m.across;
        let height = egui::lerp(37.0..=26.0, t);
        let q = Rect::from_min_size(pos2(all.left() + egui::lerp(44.0..=RAIL + 38.0, t), all.top() + 56.0 - height * 0.5), vec2(height * 7.5, height));
        look::logo_in(ui.painter(), q, 37.0 * 7.5, self.colours.dark, seen);
        if m.spot == Spot::Make && look::tap(ui, "Railshot", q).on_hover_text("Homepage").clicked() {
            *wish = Some(Do::Home);
        }
    }

    /// Put in the new version that is ready.
    pub(super) fn put_in(&mut self, ui: &Ui, asks: &mut Asks) {
        if self.demo {
            return;
        }
        match update::open_screen() {
            Ok(()) => asks.close = true,
            Err(e) => self.say(&e, true, ui.input(|i| i.time)),
        }
    }

    /// Who works right now. Engines that an AI tool has started but hasn't used for a while don't count.
    pub(super) fn at_work(&self) -> Option<String> {
        let tests = self.watcher.as_ref()?.now();
        let t = tests.iter().find(|t| t.entry.busy())?;
        Some(if t.entry.by.is_empty() { "AI".into() } else if t.entry.by.to_lowercase().contains("claude") { "Claude".into() } else { upper(&t.entry.by) })
    }

    /// The name of the open scene for people.
    pub(super) fn title(&self) -> String {
        self.scene.as_deref().map(pc::title).unwrap_or_default()
    }

    /// The large picture and the card, which every layout has in another place, and what stands around them.
    pub(super) fn large_things(&mut self, ui: &mut Ui, all: Rect, m: &Frame, time: f64, wish: &mut Option<Do>) {
        // An editor or the view of AI's work is all there is once it has come.
        if m.spot == Spot::Desk && m.before == Spot::Desk {
            return;
        }
        let (p, c) = (ui.painter().clone(), self.colours);
        let want = match m.spot {
            Spot::Make => Shown::Theme(self.shows.unwrap_or_else(|| self.scenery())),
            _ => Shown::Scene(self.project.clone(), self.scene.clone().unwrap_or_default()),
        };
        if self.pictures[1].0 != want {
            let old = std::mem::replace(&mut self.pictures[1], (want, time));
            self.pictures[0] = if old.0 == Shown::Nothing { (self.pictures[1].0.clone(), -10.0) } else { old };
        }
        // Over a page without a picture of a scene, it goes away as the page comes.
        let fades = m.spot == Spot::Desk && self.desk.is_none_or(Desk::flat) || m.before == Spot::Desk && self.pictures[0].0 == Shown::Nothing;
        let seen = if fades { 1.0 - m.seen(Spot::Desk) } else { 1.0 };
        let hero = m.hero;
        look::shadow(&p, &c, hero, 38.0, 24, 60, 0.18 * seen);
        p.rect_filled(hero, look::round(38.0), c.tile.gamma_multiply(seen));
        let come = (((time - self.pictures[1].1) / 0.4) as f32).clamp(0.0, 1.0);
        let pair = self.pictures.clone();
        for (shown, part) in [(&pair[0].0, if come < 1.0 { 1.0 } else { 0.0 }), (&pair[1].0, come)] {
            if part > 0.0 {
                self.fill(ui, shown, hero, 38.0, part * seen);
            }
        }
        if come < 1.0 {
            ui.ctx().request_repaint();
        }

        let home = m.seen(Spot::Home);
        if home > 0.0 {
            self.layer(ui, all, home, |h, ui| h.carry_on(ui, hero, wish));
        }
        let card = match (m.spot, m.before) {
            (Spot::Desk, _) => 1.0 - m.gone / 0.3,
            (_, Spot::Desk) => (m.gone - 0.25) / 0.4,
            _ => 1.0,
        };
        let card = card.clamp(0.0, 1.0);
        if card > 0.0 {
            look::shadow(&p, &c, m.card, 37.0, 20, 60, 0.16 * card);
            p.rect_filled(m.card, look::round(37.0), c.panel.gamma_multiply(card));
            let make = m.seen(Spot::Make);
            // What is written stands still while the card grows around it.
            if make > 0.0 {
                let r = Rect::from_center_size(m.card.center(), vec2(820.0, 204.0));
                self.layer(ui, m.card, make, |h, ui| h.sentence_card(ui, r, time, wish));
            }
            if home > 0.0 {
                let r = Rect::from_center_size(m.card.center(), places(Spot::Home, all).1.size());
                self.layer(ui, m.card, home, |h, ui| h.news_card(ui, r, wish));
            }
        }
        if m.spot == Spot::Make || m.before == Spot::Make {
            self.all_dials(ui, all, m, wish);
        }
        if m.spot == Spot::Home || m.before == Spot::Home {
            self.lower_half(ui, all, m, wish);
        }
    }

    /// Something that is only partly seen, and only inside of `clip`.
    pub(super) fn layer(&mut self, ui: &mut Ui, clip: Rect, seen: f32, add: impl FnOnce(&mut Self, &mut Ui)) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(clip), |ui| {
            ui.set_clip_rect(clip.intersect(ui.clip_rect()));
            ui.set_opacity(seen);
            add(self, ui);
        });
    }

    /// Fill a shape with a picture, or with our R if there is none yet.
    pub(super) fn fill(&mut self, ui: &Ui, shown: &Shown, r: Rect, corner: f32, seen: f32) {
        let p = ui.painter();
        let found = match shown {
            Shown::Nothing => None,
            Shown::Theme(id) => look::theme_picture(ui.ctx(), id),
            Shown::Scene(folder, scene) => self.scene_picture(ui.ctx(), folder, scene, r.width() > 500.0),
        };
        match found {
            Some(t) => look::picture(p, t, r, corner, Color32::WHITE.gamma_multiply(seen)),
            None => {
                p.rect_filled(r, look::round(corner), self.colours.tile.gamma_multiply(seen));
                let size = (r.height() * 0.36).min(150.0);
                look::glow(&p.with_clip_rect(r.intersect(p.clip_rect())), r.center(), size * 1.3, ORANGE, 0.3 * seen);
                look::mark_part(p, look::MARK_BODY, r.center(), size, Color32::WHITE.gamma_multiply(seen), 0.0);
                look::mark_part(p, look::MARK_CUT, r.center(), size, ORANGE.gamma_multiply(seen), 0.0);
            }
        }
    }

    /// As the scene was left here the last time, or the picture that comes along with an example.
    pub(super) fn scene_picture(&mut self, ctx: &egui::Context, folder: &Path, scene: &str, large: bool) -> Option<(egui::TextureId, Vec2)> {
        let key = (folder.to_path_buf(), scene.to_string());
        let demo = self.demo;
        let own = self.faces.entry(key).or_insert_with(|| {
            let i = if demo { None } else { image::open(project::picture(folder, scene)).ok() }?.to_rgb8();
            Some(look::rgb_texture(ctx, scene, &i))
        });
        if let Some(t) = own {
            return Some((t.id(), t.resolution_vec2()));
        }
        if large { look::theme_picture(ctx, scene) } else { look::small_picture(ctx, scene) }
    }
}

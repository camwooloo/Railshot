//! The homepage: what was open last, what is new, projects, starter games and scenes, and an idea.

use super::frame::{Frame, Shown, Spot};
use super::*;
use crate::themes::{Face, KINDS, NEWS, Novelty};

/// One picture with a name on the shelf.
struct Card {
    /// None for the black one that begins something new.
    shown: Option<Shown>,
    name: String,
    about: String,
    press: Do,
    /// A second, small button.
    other: Option<(&'static str, Do)>,
    plays: bool,
}

const WIDE: f32 = 288.0;
const APART: f32 = 14.0;

impl Home {
    /// On the large picture: the name of the open scene, and the way back to it.
    pub(super) fn carry_on(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let p = ui.painter().clone();
        look::shade(&p, r, 38.0, 1.0);
        let x = r.left() + 32.0;
        let y = r.bottom() - 80.0;
        let Some(scene) = self.scene.clone() else { return };
        let time = self.scenes.iter().find(|s| s.0 == scene).map_or(0, |s| s.1);
        let project = if self.demo { "My game".into() } else { project::name(&self.project) };
        let about = if time > 0 { format!("In {project}. Saved {}.", project::ago(time, project::now())) } else { format!("In {project}.") };
        look::text(&p, pos2(x, y - 18.0), Align2::LEFT_BOTTOM, &about, 16.0, 400.0, Color32::from_gray(0xe4));
        look::short(&p, pos2(x, y - 66.0), &self.title(), 38.0, 600.0, Color32::WHITE, r.width() - 64.0);
        let (a, q) = look::pill(ui, &self.colours, pos2(x, y), false, 50.0, Kind::Hot, Some(icon::RIGHT), "Carry on");
        if a.clicked() {
            *wish = Some(Do::Desk(Desk::Scene));
        }
        let glass = Palette { fill: Color32::from_black_alpha(130), ink: Color32::WHITE, dark: true, ..self.colours };
        if look::pill(ui, &glass, pos2(q.right() + 10.0, y), false, 50.0, Kind::Plain, Some(icon::PLAY), "Play").0.clicked() {
            *wish = Some(Do::Want(Want::Play));
        }
    }

    /// Three things from the newest notes, the version, and looking for a newer one.
    pub(super) fn news_card(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let short = pc::VERSION.trim_end_matches(".0");
        look::text(&p, r.min + vec2(26.0, 36.0), Align2::LEFT_CENTER, &format!("What's new in {short}"), 20.0, 600.0, c.ink);
        let g = look::galley(&p, "All changes", 15.0, 400.0, c.muted, f32::INFINITY);
        let q = Rect::from_center_size(pos2(r.right() - 26.0 - g.size().x * 0.5, r.top() + 36.0), g.size() + vec2(20.0, 14.0));
        let a = look::tap(ui, "All changes", q);
        p.rect_filled(q, look::round(14.0), c.fill.gamma_multiply(look::lit(ui, &a)));
        p.galley(q.center() - g.size() * 0.5, g, c.muted);
        look::focus(&p, &a, q, 14.0);
        if a.clicked() {
            *wish = Some(Do::Notes);
        }

        let (top, bottom) = (r.top() + 64.0, r.bottom() - 66.0);
        let height = ((bottom - top) / 3.0).min(86.0);
        for (i, (title, about, known)) in newest().into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + 14.0, top + i as f32 * height), vec2(r.width() - 28.0, height - 2.0));
            let a = look::tap(ui, &format!("New: {title}"), q);
            p.rect_filled(q, look::round(18.0), c.fill.gamma_multiply(look::lit(ui, &a)));
            let high = (height - 14.0).min(60.0);
            let t = Rect::from_min_size(pos2(q.left() + 8.0, q.center().y - high * 0.5), vec2(high * 1.69, high));
            match known {
                Some(n) => self.fill_small(ui, n.picture, t, 13.0),
                None => look::tile(&p, &c, t, for_words(&title), HOT),
            }
            let (x, room) = (t.right() + 14.0, q.right() - t.right() - 24.0);
            look::short(&p, pos2(x, q.center().y - 11.0), &title, 16.0, 500.0, c.ink, room);
            look::short(&p, pos2(x, q.center().y + 11.0), &about, 14.0, 400.0, c.muted, room);
            look::focus(&p, &a, q, 18.0);
            if a.clicked() {
                *wish = Some(match known {
                    None => Do::Notes,
                    Some(n) => Desk::find(n.opens).map_or_else(|| game(n.opens, true), Do::Desk),
                });
            }
        }

        let y = r.bottom() - 36.0;
        let (words, button) = match &self.newer {
            Newer::Looking => ("Looking...".to_string(), None),
            Newer::Ready(v) => (format!("{v} is ready"), Some("Update")),
            Newer::Problem(_) => ("GitHub didn't answer".into(), Some("Try again")),
            Newer::Newest => (format!("{} is the newest", pc::VERSION), Some("Check again")),
            Newer::No => (format!("You have {}", pc::VERSION), Some("Check for updates")),
        };
        look::short(&p, pos2(r.left() + 26.0, y), &words, 15.0, 400.0, c.muted, 170.0);
        match button {
            None => {
                look::arc(&p, pos2(r.right() - 44.0, y), 9.0, (ui.input(|i| i.time) * 0.8).fract() as f32, 0.3, Stroke::new(2.5, ORANGE));
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
            Some(b) => {
                let ready = matches!(self.newer, Newer::Ready(_));
                let kind = if ready { Kind::Hot } else { Kind::Plain };
                if look::pill(ui, &c, pos2(r.right() - 20.0, y - 21.0), true, 42.0, kind, Some(if ready { icon::DOWNLOAD } else { icon::AGAIN }), b).0.clicked() {
                    *wish = Some(Do::Update);
                }
            }
        }
    }

    fn fill_small(&self, ui: &Ui, id: &str, r: Rect, corner: f32) {
        ui.painter().rect_filled(r, look::round(corner), self.colours.fill);
        if let Some(t) = look::small_picture(ui.ctx(), id) {
            look::picture(ui.painter(), t, r, corner, Color32::WHITE);
        }
    }

    /// The shelf, and the card beside it. They sink away when another page comes.
    pub(super) fn lower_half(&mut self, ui: &mut Ui, all: Rect, m: &Frame, wish: &mut Option<Do>) {
        let (hero, card) = frame::home_places(all);
        let top = all.bottom() - 438.0;
        for i in 0..2 {
            let (seen, way) = m.come(Spot::Home, 0.06 + 0.07 * i as f32);
            if seen <= 0.0 {
                continue;
            }
            let top = top + way * 120.0;
            if i == 0 {
                let r = Rect::from_min_size(pos2(hero.left(), top), vec2(hero.width(), 306.0));
                self.layer(ui, all, seen, |h, ui| h.shelf(ui, r, wish));
            } else {
                let r = Rect::from_min_size(pos2(card.left(), top), vec2(card.width(), 296.0));
                self.layer(ui, all, seen, |h, ui| if h.clips.is_empty() { h.idea(ui, r, wish) } else { h.clip_card(ui, r, wish) });
            }
        }
    }

    fn shelf(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let c = self.colours;
        let float = Palette { fill: c.panel, ..c };
        let (_, pressed) = self.segments(ui, r.min, &["Your projects", "Starter games", "Scenes"], self.shelf);
        if let Some(i) = pressed {
            (self.shelf, self.slid) = (i, 0.0);
        }
        let cards = self.cards();
        let long = cards.len() as f32 * (WIDE + APART) - APART;
        let most = (long - r.width()).max(0.0);
        let mut x = r.right();
        if most > 0.0 {
            for (name, path, by) in [("Further", icon::RIGHT, 1.0), ("Back", icon::LEFT, -1.0)] {
                if look::round_button(ui, &c, name, pos2(x - 21.0, r.top() + 21.0), 42.0, path, Some(c.panel)).clicked() {
                    let page = ((r.width() + APART) / (WIDE + APART)).floor().max(1.0) * (WIDE + APART);
                    self.slid = ((self.slid / (WIDE + APART)).round() * (WIDE + APART) + by * page).clamp(0.0, most);
                }
                x -= 50.0;
            }
        }
        let (a, q) = look::pill(ui, &float, pos2(x, r.top()), true, 42.0, Kind::Plain, Some(icon::IMPORT), "Import");
        self.under.insert("import", q);
        if a.clicked() {
            *wish = Some(Do::Pop(Pop::Import));
        }
        let (a, q) = look::pill(ui, &float, pos2(q.left() - 8.0, r.top()), true, 42.0, Kind::Plain, Some(icon::FOLDER), "Open a project");
        self.under.insert("projects", q);
        if a.clicked() {
            *wish = Some(Do::Pop(Pop::Projects));
        }

        // The cards, which can be moved with the wheel too.
        let row = Rect::from_min_max(pos2(r.left(), r.top() + 56.0), r.max);
        let a = ui.interact(row, ui.scope_id().with("shelf"), Sense::hover());
        if a.contains_pointer() && most > 0.0 {
            let by: f32 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, unit, .. } = e { (delta.x + delta.y) * if *unit == egui::MouseWheelUnit::Point { 1.0 } else { 90.0 } } else { 0.0 }).sum());
            self.slid -= by;
        }
        self.slid = self.slid.clamp(0.0, most);
        let slid = ui.ctx().animate_value_with_time(ui.scope_id().with(("slid", self.shelf)), self.slid, 0.3);
        ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
            // A little more at the sides, for the line around what the keyboard has chosen.
            ui.set_clip_rect(row.expand2(vec2(5.0, 0.0)).intersect(ui.clip_rect()));
            for (i, k) in cards.into_iter().enumerate() {
                let q = Rect::from_min_size(pos2(row.left() + i as f32 * (WIDE + APART) - slid, row.top() + 4.0), vec2(WIDE, 180.0));
                if q.right() > row.left() && q.left() < row.right() {
                    self.card(ui, q, k, i, wish);
                }
            }
        });
    }

    fn cards(&self) -> Vec<Card> {
        let now = project::now();
        match self.shelf {
            0 => {
                let new = Card { shown: None, name: "Create something new".into(), about: "Five dials and one sentence".into(), press: Do::Make, other: None, plays: false };
                let mine = self.recent.iter().map(|r| Card {
                    shown: Some(Shown::Scene(r.folder.clone(), r.scene.clone())),
                    name: if self.demo { r.folder.display().to_string() } else { project::name(&r.folder) },
                    about: if r.folder == self.project { "Open now".into() } else { upper(&project::ago(r.time, now)) },
                    press: Do::Project(r.folder.clone()),
                    other: None,
                    plays: false,
                });
                std::iter::once(new).chain(mine).collect()
            }
            1 => GAMES.iter().map(|g| Card { shown: Some(Shown::Theme(g.id)), name: g.name.into(), about: g.about.into(), press: game(g.id, true), other: Some(("Edit", game(g.id, false))), plays: true }).collect(),
            _ => {
                let empty = Card { shown: None, name: "Empty scene".into(), about: "A player and an open meadow".into(), press: game("blank", false), other: None, plays: false };
                let mine = self.scenes.iter().map(|(s, t)| Card {
                    shown: Some(Shown::Scene(self.project.clone(), s.clone())),
                    name: pc::title(s),
                    about: if *t > 0 { format!("Saved {}", project::ago(*t, now)) } else { String::new() },
                    press: scene(s, false),
                    other: Some(("Play", scene(s, true))),
                    plays: false,
                });
                std::iter::once(empty).chain(mine).collect()
            }
        }
    }

    fn card(&mut self, ui: &mut Ui, q: Rect, k: Card, number: usize, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let a = ui.push_id(number, |ui| look::tap(ui, &k.name, q)).inner;
        let lit = look::lit(ui, &a);
        match &k.shown {
            Some(Shown::Theme(id)) => self.fill_small(ui, id, q, 26.0),
            Some(s) => self.fill(ui, s, q, 26.0, 1.0),
            None => {
                p.rect_filled(q, look::round(26.0), c.tile);
                look::glow(&p.with_clip_rect(q.shrink(1.0).intersect(p.clip_rect())), pos2(q.center().x, q.bottom() - 6.0), 130.0, ORANGE, 0.5 + 0.2 * lit);
                let d = 17.0 + lit * 3.0;
                p.line_segment([q.center() - vec2(d, 0.0), q.center() + vec2(d, 0.0)], Stroke::new(2.5, HOT));
                p.line_segment([q.center() - vec2(0.0, d), q.center() + vec2(0.0, d)], Stroke::new(2.5, HOT));
            }
        }
        if k.shown.is_some() && lit > 0.0 {
            p.circle_filled(q.center(), 27.0, c.tile.gamma_multiply(0.85 * lit));
            look::icon(&p, if k.plays { icon::PLAY } else { icon::RIGHT }, q.center() + vec2(1.0, 0.0), 22.0, 2.0, HOT.gamma_multiply(lit));
        }
        look::focus(&p, &a, q, 26.0);
        if a.clicked() {
            *wish = Some(k.press);
        }
        let room = WIDE - if k.other.is_some() { 84.0 } else { 12.0 };
        look::short(&p, pos2(q.left() + 6.0, q.bottom() + 20.0), &k.name, 17.0, 500.0, c.ink, room);
        look::short(&p, pos2(q.left() + 6.0, q.bottom() + 41.0), &k.about, 14.0, 400.0, c.muted, room);
        if let Some((words, what)) = k.other {
            let e = Rect::from_min_size(pos2(q.right() - 62.0, q.bottom() + 12.0), vec2(60.0, 32.0));
            let a = look::tap(ui, &format!("{words} {}", k.name), e);
            p.rect_filled(e, look::round(16.0), look::hover(&c, c.panel, look::lit(ui, &a)));
            look::text(&p, e.center(), Align2::CENTER_CENTER, words, 14.0, 500.0, c.ink);
            look::focus(&p, &a, e, 16.0);
            if a.clicked() {
                *wish = Some(what);
            }
        }
    }

    /// Another game to make each day.
    fn idea(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let day = (project::now() / 86_400) as usize;
        let (k, t) = (day * 5 % KINDS.len(), day * 7 % THEMES.len());
        look::panel(&p, &c, r, 38.0);
        let q = Rect::from_min_size(r.min, vec2(r.width(), 208.0));
        p.rect_filled(q, top_round(38), c.tile);
        if let Face::Picture(id) = THEMES[t].face
            && let Some(i) = look::small_picture(ui.ctx(), id)
        {
            look::picture_round(&p, i, q, top_round(38), Color32::WHITE);
        }
        badge(&p, r.min + vec2(16.0, 16.0), "An idea for today");
        let y = (q.bottom() + r.bottom()) * 0.5;
        look::short(&p, pos2(r.left() + 24.0, y - 11.0), &upper(KINDS[k].words), 17.0, 600.0, c.ink, r.width() - 170.0);
        look::short(&p, pos2(r.left() + 24.0, y + 12.0), &format!("In {}", THEMES[t].words), 14.0, 400.0, c.muted, r.width() - 170.0);
        if look::pill(ui, &c, pos2(r.right() - 20.0, y - 21.0), true, 42.0, Kind::Plain, Some(icon::SPARK), "Try it").0.clicked() {
            *wish = Some(Do::Idea(k, t));
        }
    }
}

/// A few words on a picture.
pub(super) fn badge(p: &egui::Painter, at: Pos2, words: &str) {
    let g = look::galley(p, words, 14.0, 500.0, Color32::WHITE, f32::INFINITY);
    let b = Rect::from_min_size(at, g.size() + vec2(26.0, 12.0));
    p.rect_filled(b, look::round(16.0), Color32::from_black_alpha(205));
    p.galley(b.center() - g.size() * 0.5, g, Color32::WHITE);
}

pub(super) fn top_round(corner: u8) -> egui::CornerRadius {
    egui::CornerRadius { nw: corner, ne: corner, sw: 0, se: 0 }
}

/// What the newest notes say in bold, without saying the same twice. What has a picture comes first.
fn newest() -> Vec<(String, String, Option<&'static Novelty>)> {
    let mut all: Vec<(String, String, Option<&'static Novelty>)> = vec![];
    for (title, about) in notes::all().iter().take(4).flat_map(|n| n.titles()) {
        let known = NEWS.iter().find(|n| n.title == title);
        if all.iter().all(|a| a.0 != title) {
            let about = known.map_or(about, |k| k.about.into());
            all.push((title, about, known));
        }
    }
    all.sort_by_key(|a| a.2.is_none());
    all.truncate(3);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_something_new_to_show() {
        let all = newest();
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|a| a.0.len() > 3 && a.1.len() > 5 && !a.0.contains(':')), "{:?}", all.iter().map(|a| (&a.0, &a.1)).collect::<Vec<_>>());
    }
}

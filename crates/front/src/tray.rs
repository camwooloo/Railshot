//! The small window of the icon beside the clock: what AI tools are trying out right now, and the buttons for all of it.

use crate::home::{for_words, upper};
use crate::look::{self, EMBER, GREEN, HOT, Kind, ORANGE, Palette, icon};
use crate::pc::{Light, Settings};
use crate::themes::THEMES;
use crate::watch::{Entry, Test, Watcher};
use crate::window::{Asks, View};
use egui::{Align2, Color32, Key, Painter, Rect, ScrollArea, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::time::Duration;

pub const SIZE: Vec2 = vec2(420.0, 728.0);

/// What the person wants. Only the program of the icon can do it.
pub enum Want {
    Show(Entry),
    Stop(Entry),
    HideAll,
    StopAll,
    AtOnce(usize),
    /// The program itself.
    Railshot,
}

#[derive(Default)]
pub struct Flyout {
    watcher: Option<Watcher>,
    pub wants: Vec<Want>,
    /// The program that holds the tests back, or an empty text while a game of ours is played.
    pub busy: Option<String>,
    /// How many tests may run at once.
    pub at_once: usize,
    /// The test with the large picture.
    chosen: Option<u32>,
    /// Those that were told to stop, and are still at it.
    stopping: Vec<u32>,
    light: Light,
    demo: Option<Vec<Test>>,
}

impl Flyout {
    pub fn new(at_once: usize) -> Self {
        Self { at_once, light: Settings::load().light, ..Default::default() }
    }

    /// Made up, for pictures: `tray:tests=3` or `tray:`, with `busy` while the PC is needed.
    pub fn demo(scene: &str, dark: bool) -> Self {
        let mut f = Self { at_once: 4, light: if dark { Light::Dark } else { Light::Light }, ..Default::default() };
        let mut tests = vec![];
        for w in scene.split(',') {
            match w.split_once('=').unwrap_or((w, "")) {
                ("busy", _) => f.busy = Some("blender".into()),
                ("tests", n) => tests = examples(n.parse().unwrap_or(1)),
                _ => {}
            }
        }
        f.demo = Some(tests);
        f
    }

    fn tests(&mut self, ui: &Ui) -> Vec<Test> {
        if let Some(d) = &mut self.demo {
            for (i, t) in d.iter_mut().enumerate().filter(|(_, t)| t.entry.waiting.is_none()) {
                let of = look::theme_texture(ui.ctx(), THEMES[[6, 0, 3, 9][i % 4] % THEMES.len()].id);
                t.picture = t.picture.take().or(of);
            }
            return d.clone();
        }
        let w = self.watcher.get_or_insert_with(|| Watcher::new(ui.ctx()));
        w.look(true);
        w.now()
    }
}

fn examples(n: usize) -> Vec<Test> {
    let about = [
        ("A walk through the dungeon", "Claude Code", "walked to the door", "dungeon-escape"),
        ("Wind over the red moor", "Claude Code", "changed the look", "red-moor"),
        ("Fight in the ruins", "Claude", "took a picture", "ember-ruins"),
        ("Quiet village in the morning", "Claude Code", "", "village-quest"),
    ];
    let steps = ["took a picture", "moved 3 objects", "ran the script", "opened the scene"];
    (0..n)
        .map(|i| {
            let (title, by, doing, scene) = about[i % about.len()];
            let waiting = doing.is_empty().then(|| "Waiting for a free place".to_string());
            Test {
                entry: Entry { pid: i as u32 + 1, name: format!("test-{i}"), about: title.into(), by: by.into(), port: Some(1), background: true, waiting, ..Default::default() },
                doing: doing.into(),
                scene: scene.into(),
                recent: steps.iter().enumerate().map(|(i, s)| ([1, 9, 24, 70][i], s.to_string())).collect(),
                ..Default::default()
            }
        })
        .collect()
}

pub fn count(tests: usize, waiting: usize) -> String {
    let words = match tests {
        0 if waiting == 0 => return "Nothing is running".into(),
        1 => "1 test is running".to_string(),
        n => format!("{n} tests are running"),
    };
    if waiting > 0 { format!("{words}, {waiting} waiting") } else { words }
}

fn ago(seconds: u64) -> String {
    match seconds {
        0..5 => "just now".into(),
        5..100 => format!("{seconds} s ago"),
        _ => format!("{} min ago", seconds / 60),
    }
}

fn title(t: &Test) -> String {
    upper([&t.entry.about, &t.scene, &t.entry.name].into_iter().find(|w| !w.is_empty()).map_or("", |w| w))
}

impl View for Flyout {
    fn ui(&mut self, ui: &mut Ui, asks: &mut Asks) {
        let dark = match self.light {
            Light::Auto => ui.ctx().system_theme() == Some(egui::Theme::Dark),
            l => l == Light::Dark,
        };
        let c = if dark { look::DARK } else { look::LIGHT };
        look::recolour(ui.ctx(), &c);
        let tests = self.tests(ui);
        self.stopping.retain(|p| tests.iter().any(|t| t.entry.pid == *p));
        let all = ui.ctx().content_rect();
        let p = ui.painter().clone();
        look::ground(&p, &c, all, pos2(all.right() + 30.0, 210.0), 330.0);
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            asks.close = true;
        }

        // The head
        look::mark(&p, pos2(38.0, 42.0), 36.0, c.ink);
        let waiting = tests.iter().filter(|t| t.entry.waiting.is_some()).count();
        look::text(&p, pos2(70.0, 33.0), Align2::LEFT_CENTER, &count(tests.len() - waiting, waiting), 18.0, 650.0, c.ink);
        let (words, color) = match &self.busy {
            Some(b) if b.is_empty() => ("They hold back while you play".into(), ORANGE),
            Some(b) => (format!("They hold back while {b} needs the PC"), ORANGE),
            None if tests.is_empty() => ("Ask AI to try something out".into(), c.dots),
            None => ("Quietly, behind everything else".into(), GREEN),
        };
        p.circle_filled(pos2(74.0, 55.0), 3.5, color);
        look::short(&p, pos2(84.0, 55.0), &words, 13.5, 450.0, c.muted, all.width() - 84.0 - 54.0);
        if look::round_button(ui, &c, "Close", pos2(all.right() - 34.0, 42.0), 36.0, icon::CLOSE, None).clicked() {
            asks.close = true;
        }

        let foot = Rect::from_min_max(pos2(14.0, all.bottom() - 138.0), all.max - Vec2::splat(14.0));
        let body = Rect::from_min_max(pos2(14.0, 80.0), pos2(all.right() - 14.0, foot.top() - 12.0));
        if tests.is_empty() {
            nobody(ui, &c, body);
        } else {
            self.list(ui, &c, body, &tests);
        }
        self.foot(ui, &c, foot, &tests);
        if tests.iter().any(|t| t.entry.waiting.is_none()) {
            // Only the small light on the picture moves.
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
    }
}

/// Nothing is running, so this says what would be seen.
fn nobody(ui: &Ui, c: &Palette, r: Rect) {
    let p = ui.painter();
    look::shadow(p, c, r, 28.0, 14, 40, 0.16);
    p.rect_filled(r, look::round(28.0), c.tile);
    if let Some(t) = look::theme_picture(ui.ctx(), THEMES[0].id) {
        look::picture(p, t, r, 28.0, Color32::from_gray(0x62));
    }
    let at = r.center() - vec2(0.0, 44.0);
    look::glow(p, at, 110.0, ORANGE, 0.35);
    p.circle_filled(at, 46.0, look::DARK.tile);
    look::dashed_ring(p, at, 53.0, Stroke::new(1.5, Color32::from_white_alpha(150)));
    look::icon(p, icon::EYE, at, 34.0, 1.8, HOT);
    look::text(p, pos2(at.x, at.y + 88.0), Align2::CENTER_CENTER, "All quiet", 24.0, 650.0, Color32::WHITE);
    look::lines(p, pos2(at.x, at.y + 108.0), Align2::CENTER_TOP, "When AI builds or tests something, you see it here, live.", 15.0, 450.0, Color32::from_gray(0xe2), 260.0);
}

impl Flyout {
    fn list(&mut self, ui: &mut Ui, c: &Palette, r: Rect, tests: &[Test]) {
        let first = tests.iter().find(|t| t.entry.waiting.is_none()).unwrap_or(&tests[0]);
        let t = tests.iter().find(|t| Some(t.entry.pid) == self.chosen).unwrap_or(first);
        ui.scope_builder(egui::UiBuilder::new().max_rect(r.expand2(vec2(14.0, 0.0))), |ui| {
            ui.spacing_mut().scroll = egui::style::ScrollStyle { bar_width: 6.0, ..egui::style::ScrollStyle::floating() };
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let others = tests.len() - 1;
                let high = 378.0 + if others > 0 { 12.0 + others as f32 * 76.0 } else { 0.0 };
                let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
                let card = Rect::from_min_size(all.min + vec2(14.0, 0.0), vec2(r.width(), 378.0));
                self.card(ui, c, card, t);
                for (i, o) in tests.iter().filter(|o| o.entry.pid != t.entry.pid).enumerate() {
                    let q = Rect::from_min_size(pos2(card.left(), card.bottom() + 12.0 + i as f32 * 76.0), vec2(r.width(), 68.0));
                    self.row(ui, c, q, o);
                }
            });
        });
    }

    /// The one that is looked at.
    fn card(&mut self, ui: &Ui, c: &Palette, r: Rect, t: &Test) {
        let p = ui.painter().clone();
        look::shadow(&p, c, r, 28.0, 8, 26, 0.10);
        p.rect_filled(r, look::round(28.0), c.panel);
        let seen = Rect::from_min_size(r.min + Vec2::splat(8.0), vec2(r.width() - 16.0, 198.0));
        let a = look::tap(ui, "Open its window", seen);
        picture(&p, c, seen, 21.0, t);
        if t.picture.is_none() {
            let words = t.entry.waiting.clone().or(t.trouble.clone()).unwrap_or_else(|| if t.entry.measures { "No picture while speed is measured" } else if t.entry.films { "Films a clip of what has changed" } else { "The picture is on its way" }.into());
            look::text(&p, seen.center(), Align2::CENTER_CENTER, &words, 15.0, 450.0, Color32::from_gray(0xb8));
        } else {
            let live = Rect::from_min_size(seen.min + Vec2::splat(12.0), vec2(62.0, 28.0));
            p.rect_filled(live, look::round(14.0), Color32::from_black_alpha(170));
            let beat = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
            p.circle_filled(live.left_center() + vec2(15.0, 0.0), 4.0, HOT.gamma_multiply(0.45 + 0.55 * beat));
            look::text(&p, live.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, "Live", 13.0, 600.0, Color32::WHITE);
        }
        let lit = look::lit(ui, &a);
        if lit > 0.0 && t.entry.port.is_some() {
            p.rect_filled(seen, look::round(21.0), Color32::from_black_alpha((90.0 * lit) as u8));
            p.circle_filled(seen.center(), 27.0, ORANGE.gamma_multiply(lit));
            look::icon(&p, icon::EYE, seen.center(), 24.0, 2.0, EMBER.gamma_multiply(lit));
        }
        look::focus(&p, &a, seen, 21.0);
        if a.clicked() && t.entry.port.is_some() {
            self.wants.push(Want::Show(t.entry.clone()));
        }
        let (x, wide) = (r.left() + 20.0, r.width() - 40.0);
        look::short(&p, pos2(x, seen.bottom() + 22.0), &title(t), 17.0, 650.0, c.ink, wide);
        let from: Vec<String> = [crate::pc::title(&t.scene), t.entry.by.clone(), if t.errors > 0 { format!("{} script errors", t.errors) } else { String::new() }].into_iter().filter(|w| !w.is_empty()).collect();
        look::short(&p, pos2(x, seen.bottom() + 43.0), &from.join("  ·  "), 13.5, 450.0, if t.errors > 0 { ORANGE } else { c.muted }, wide);

        // What it did last.
        let y = seen.bottom() + 71.0;
        let stopping = self.stopping.contains(&t.entry.pid);
        for (i, (when, words)) in t.recent.iter().take(2).enumerate() {
            let y = y + i as f32 * 25.0;
            look::icon(&p, for_words(words), pos2(x + 8.0, y), 15.0, 1.9, if i == 0 { ORANGE } else { c.muted });
            look::short(&p, pos2(x + 26.0, y), &upper(words), 14.0, if i == 0 { 550.0 } else { 450.0 }, if i == 0 { c.ink } else { c.muted }, wide - 110.0);
            look::text(&p, pos2(r.right() - 20.0, y), Align2::RIGHT_CENTER, &ago(*when), 12.5, 450.0, c.muted);
        }
        if t.recent.is_empty() {
            let words = if t.doing.is_empty() { "Getting ready".into() } else { upper(&t.doing) };
            look::short(&p, pos2(x, y), &words, 14.0, 450.0, c.muted, wide);
        }
        let y = r.bottom() - 52.0;
        if t.entry.port.is_some() {
            let words = if t.entry.open { "Show its window" } else { "Open its window" };
            if look::pill(ui, c, pos2(r.left() + 12.0, y), false, 40.0, Kind::Plain, Some(icon::EYE), words).0.clicked() {
                self.wants.push(Want::Show(t.entry.clone()));
            }
        }
        if look::pill(ui, c, pos2(r.right() - 12.0, y), true, 40.0, Kind::Plain, Some(icon::STOP), if stopping { "Stopping" } else { "Stop" }).0.on_hover_text("Unsaved changes go into a file of their own").clicked() && !stopping {
            self.stopping.push(t.entry.pid);
            self.wants.push(Want::Stop(t.entry.clone()));
        }
    }

    fn row(&mut self, ui: &Ui, c: &Palette, r: Rect, t: &Test) {
        let p = ui.painter().clone();
        let a = look::tap(ui, &format!("Look at {} {}", title(t), t.entry.pid), r);
        p.rect_filled(r, look::round(20.0), look::hover(c, c.panel, look::lit(ui, &a)));
        let small = Rect::from_min_size(r.min + Vec2::splat(7.0), vec2(90.0, 54.0));
        picture(&p, c, small, 14.0, t);
        if t.picture.is_none() {
            look::icon(&p, icon::TESTS, small.center(), 20.0, 1.8, HOT);
        }
        let wide = r.width() - 110.0 - 54.0;
        look::short(&p, pos2(r.left() + 110.0, r.top() + 24.0), &title(t), 14.5, 600.0, c.ink, wide);
        let stopping = self.stopping.contains(&t.entry.pid);
        let doing = match &t.entry.waiting {
            _ if stopping => "Stopping".into(),
            Some(w) => w.clone(),
            None if t.doing.is_empty() => "Running".into(),
            None => upper(&t.doing),
        };
        look::short(&p, pos2(r.left() + 110.0, r.top() + 44.0), &doing, 13.0, 450.0, c.muted, wide);
        look::focus(&p, &a, r, 20.0);
        if look::round_button(ui, c, &format!("Stop {}", t.entry.pid), pos2(r.right() - 32.0, r.center().y), 36.0, icon::STOP, None).on_hover_text("Stop").clicked() && !stopping {
            self.stopping.push(t.entry.pid);
            self.wants.push(Want::Stop(t.entry.clone()));
        } else if a.clicked() {
            self.chosen = Some(t.entry.pid);
        }
    }

    /// The buttons for everything at once.
    fn foot(&mut self, ui: &Ui, c: &Palette, r: Rect, tests: &[Test]) {
        let p = ui.painter().clone();
        look::shadow(&p, c, r, 28.0, 8, 26, 0.10);
        p.rect_filled(r, look::round(28.0), c.panel);
        let y = r.top() + 32.0;
        look::text(&p, pos2(r.left() + 20.0, y), Align2::LEFT_CENTER, "At once", 14.5, 550.0, c.ink);
        // How many of them.
        let q = Rect::from_center_size(pos2(r.left() + 134.0, y), vec2(112.0, 40.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        look::text(&p, q.center(), Align2::CENTER_CENTER, &self.at_once.to_string(), 16.0, 650.0, c.ink);
        for (x, sign, to) in [(q.left() + 20.0, "Fewer", self.at_once.saturating_sub(1)), (q.right() - 20.0, "More", self.at_once + 1)] {
            let fits = (1..=16).contains(&to);
            let b = Rect::from_center_size(pos2(x, y), Vec2::splat(32.0));
            let a = look::tap(ui, sign, b).on_hover_text("How many tests may run at the same time");
            p.circle_filled(b.center(), 16.0, c.ink.gamma_multiply(0.09 * look::lit(ui, &a)));
            look::icon(&p, if sign == "More" { icon::PLUS } else { icon::MINIMISE }, b.center(), 15.0, 2.2, if fits { c.ink } else { c.dots });
            look::focus(&p, &a, b, 16.0);
            if a.clicked() && fits {
                self.at_once = to;
                self.wants.push(Want::AtOnce(to));
            }
        }
        // What doesn't help now is pale and can't be pressed.
        for (x, name, path, on) in [
            (r.right() - 82.0, "Hide all their windows", icon::HIDDEN, tests.iter().any(|t| t.entry.open)),
            (r.right() - 34.0, "Stop everything", icon::STOP, !tests.is_empty()),
        ] {
            if on {
                if look::round_button(ui, c, name, pos2(x, y), 40.0, path, Some(c.fill)).on_hover_text(name).clicked() {
                    if path == icon::STOP {
                        self.stopping = tests.iter().map(|t| t.entry.pid).collect();
                        self.wants.push(Want::StopAll);
                    } else {
                        self.wants.push(Want::HideAll);
                    }
                }
            } else {
                look::icon(&p, path, pos2(x, y), 18.0, 2.0, c.dots);
            }
        }
        let b = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 62.0), r.max - Vec2::splat(12.0));
        let a = look::tap(ui, "Open Railshot", b);
        p.rect_filled(b, look::round(25.0), look::mix(ORANGE, Color32::WHITE, 0.13 * look::lit(ui, &a)));
        look::text(&p, b.center(), Align2::CENTER_CENTER, "Open Railshot", 16.0, 600.0, EMBER);
        look::icon(&p, icon::RIGHT, pos2(b.right() - 26.0, b.center().y), 17.0, 2.2, EMBER);
        look::focus(&p, &a, b, 25.0);
        if a.clicked() {
            self.wants.push(Want::Railshot);
        }
    }
}

fn picture(p: &Painter, c: &Palette, r: Rect, corner: f32, t: &Test) {
    p.rect_filled(r, look::round(corner), if c.dark { c.fill } else { c.tile });
    if let Some(i) = &t.picture {
        look::picture(p, (i.id(), i.resolution_vec2()), r, corner, Color32::WHITE);
    }
}

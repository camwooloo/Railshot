//! The frame of the program: the rail at the left, the top, and the home page with its three dials.
//! The engine puts its editors into the frame, so everything stays in one window.

use crate::look::{self, HOT, Kind, ORANGE, Palette, icon};
use crate::pc::{self, Light, Settings};
use crate::themes::{self, FEELINGS, GAMES, JOBS, LOOKS, THEMES, TOOLS};
use crate::watch::{self, Test, Watcher};
use crate::window::{Asks, View};
use crate::{claude, notes, update};
use egui::{Align2, Color32, Id, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const SIZE: Vec2 = vec2(1440.0, 900.0);
const RAIL: f32 = 136.0;

/// How large everything is painted in a window of this size.
pub fn zoom(window: Vec2) -> f32 {
    crate::window::zoom(&crate::window::Shape { title: "", size: SIZE, flexible: true }, window)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    /// What to ask an AI tool for.
    Ask,
    Games,
    Scenes,
    Settings,
}

/// The editors, in the order of the rail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Desk {
    Scene,
    Land,
    Characters,
    Motions,
    Looks,
    Graphics,
    Blocks,
    /// NVIDIA's SimReady assets.
    Assets,
    Effects,
    Menus,
    Cutscenes,
    Music,
    Controls,
    Roblox,
    Unreal,
}

impl Desk {
    pub const ALL: [Self; 15] = [Self::Scene, Self::Land, Self::Characters, Self::Motions, Self::Looks, Self::Graphics, Self::Blocks, Self::Assets, Self::Effects, Self::Menus, Self::Cutscenes, Self::Music, Self::Controls, Self::Roblox, Self::Unreal];
    /// It only has buttons and no picture of a scene, so nothing moves by itself.
    pub fn flat(self) -> bool {
        matches!(self, Self::Music | Self::Controls | Self::Roblox | Self::Unreal)
    }
    pub fn name(self) -> &'static str {
        self.tool().name
    }
    fn tool(self) -> &'static themes::Tool {
        &TOOLS[self as usize]
    }
}

/// What the engine has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Scene { name: String, play: bool },
    /// `plain` leaves out realistic materials.
    Game { id: &'static str, play: bool, plain: bool },
    NewCharacter,
    Import(PathBuf),
    /// Another project folder. Everything starts anew with it.
    Project(PathBuf),
    /// Try the open scene right away.
    Play,
    /// Make a program of the project.
    Export,
}

/// Everything that can be pressed and does more than change this window.
#[derive(Clone, Debug, PartialEq)]
enum Do {
    Go(Page),
    /// What is new, in the settings.
    Notes,
    Watch,
    Desk(Desk),
    Want(Want),
    Import,
    Sentence(String),
    Look(&'static str, &'static str),
    Job(usize),
    Theme(usize),
    Connect,
    Folder,
    Search,
}

enum News {
    Claude(claude::State, Option<Result<(), String>>),
    Scenes(Vec<String>),
    Update(Result<Option<String>, String>),
    Chosen(Option<PathBuf>),
    Folder(Option<PathBuf>),
}

#[derive(Clone, Debug, PartialEq)]
enum Newer {
    /// Nothing is known, or there is nothing.
    No,
    Looking,
    Ready(String),
    Problem(String),
    /// Somebody has asked, and there is nothing newer.
    Newest,
}

struct Note {
    words: String,
    bad: bool,
    until: f64,
}

pub struct Home {
    settings: Settings,
    /// AI tools may run scripts in Blender.
    scripts: bool,
    colours: Palette,
    project: PathBuf,
    scenes: Vec<String>,
    dials: [usize; 3],
    /// Where the pointers of the dials are, in steps. They turn on and never jump back.
    turned: [f32; 3],
    /// The person's own words, once they have changed the sentence.
    own: Option<String>,
    copied: f64,
    page: Page,
    page_since: f64,
    menu: bool,
    find: String,
    chosen: usize,
    /// A picture other than that of the theme.
    shows: Option<&'static str>,
    pictures: [(&'static str, f64); 2],
    claude: claude::State,
    claude_known: bool,
    claude_busy: bool,
    claude_card: bool,
    claude_said: Option<Result<(), String>>,
    newer: Newer,
    looked: Option<Instant>,
    watcher: Option<Watcher>,
    watching: bool,
    watched: Option<u32>,
    /// The editor that is open.
    pub desk: Option<Desk>,
    /// For the engine to do.
    pub wants: Vec<Want>,
    /// The scene that is open, if there is an engine that can play it.
    pub game: Option<String>,
    asking: bool,
    note: Option<Note>,
    /// The version before the update, while the window with what is new since then is open.
    updated: Option<String>,
    /// The versions whose notes are unfolded.
    unfolded: BTreeSet<&'static str>,
    /// Bring the notes into view.
    to_notes: bool,
    send: Sender<News>,
    news: Receiver<News>,
    begun: bool,
    guest: bool,
    /// Only for pictures of this window: nothing outside of it is asked or changed.
    demo: bool,
}

impl Home {
    pub fn new() -> Result<Self, String> {
        let mut settings = Settings::load();
        let project = pc::project(&mut settings)?;
        // Only in installed copies, and only if this version has notes.
        let updated = settings.seen.clone().filter(|old| pc::examples().is_some() && !notes::since(old).is_empty());
        Ok(Self { updated, ..Self::with(settings, project) })
    }

    /// Around an engine that was started for one project, by hand or by an AI tool. It leaves updates to the program.
    pub fn guest(project: PathBuf) -> Self {
        Self { guest: true, ..Self::with(Settings::load(), project) }
    }

    fn with(settings: Settings, project: PathBuf) -> Self {
        let (send, news) = channel();
        Self {
            settings,
            scripts: false,
            colours: look::LIGHT,
            project,
            scenes: vec![],
            dials: [0; 3],
            turned: [0.0; 3],
            own: None,
            copied: -10.0,
            page: Page::Ask,
            page_since: -10.0,
            menu: true,
            find: String::new(),
            chosen: 0,
            shows: None,
            pictures: [(THEMES[0].id, -10.0); 2],
            claude: Default::default(),
            claude_known: false,
            claude_busy: false,
            claude_card: false,
            claude_said: None,
            newer: Newer::No,
            looked: None,
            watcher: None,
            watching: false,
            watched: None,
            desk: None,
            wants: vec![],
            game: None,
            asking: false,
            note: None,
            updated: None,
            unfolded: [pc::VERSION].into(),
            to_notes: false,
            send,
            news,
            begun: false,
            guest: false,
            demo: false,
        }
    }

    /// For pictures: `scene` is a page, or `off` and `connected` for Claude, with words such as `theme=4` between commas.
    pub fn demo(scene: &str, dark: bool, project: PathBuf) -> Self {
        use claude::{Link, State};
        let settings = Settings { light: if dark { Light::Dark } else { Light::Light }, ..Default::default() };
        let scenes = pc::scenes(&project);
        let mut h = Self { demo: true, scenes, claude_known: true, claude: State { code: Link::On, desktop: Link::Missing }, ..Self::with(settings, project) };
        for w in scene.split(',') {
            let (word, value) = w.split_once('=').unwrap_or((w, ""));
            let n = value.parse().unwrap_or(0);
            match word {
                "job" => h.dials[0] = n % JOBS.len(),
                "theme" => h.dials[1] = n % THEMES.len(),
                "feeling" => h.dials[2] = n % FEELINGS.len(),
                "desk" => h.desk = Some(Desk::ALL[n % Desk::ALL.len()]),
                "asking" => h.asking = true,
                "games" => h.page = Page::Games,
                "scenes" => h.page = Page::Scenes,
                "settings" => h.page = Page::Settings,
                "closed" => h.menu = false,
                "find" => h.find = value.into(),
                "watch" => h.watching = true,
                "off" => h.claude = State { code: Link::Off, desktop: Link::Off },
                "none" => h.claude = State::default(),
                "card" => h.claude_card = true,
                "notes" => (h.page, h.to_notes) = (Page::Settings, true),
                "unfold" => h.unfolded = notes::all().iter().map(|n| n.version).collect(),
                "updated" => h.updated = Some(value.into()),
                "update" => h.newer = Newer::Ready("0.3.0".into()),
                _ => {}
            }
        }
        h.turned = h.dials.map(|d| d as f32);
        h.pictures = [(THEMES[h.dials[1]].id, -10.0); 2];
        h
    }

    fn begin(&mut self, ctx: &egui::Context) {
        if self.demo {
            if self.watching {
                self.watcher = Some(Watcher::new(ctx));
            }
            return;
        }
        self.watcher = Some(Watcher::new(ctx));
        self.look_around(ctx);
        if !self.guest {
            self.look_for_update(ctx, false);
            std::thread::spawn(update::tidy);
        }
    }

    fn in_background(&self, ctx: &egui::Context, work: impl FnOnce() -> News + Send + 'static) {
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(work());
            ctx.request_repaint();
        });
    }

    fn look_around(&self, ctx: &egui::Context) {
        self.in_background(ctx, || News::Claude(claude::state(), None));
        let project = self.project.clone();
        self.in_background(ctx, move || News::Scenes(pc::scenes(&project)));
    }

    /// `asked` by the person, or by itself.
    fn look_for_update(&mut self, ctx: &egui::Context, asked: bool) {
        self.looked = Some(Instant::now());
        // A copy that nobody installed is updated with git.
        if self.newer == Newer::Looking || pc::examples().is_none() || !(asked || self.settings.updates) {
            return;
        }
        if asked {
            self.newer = Newer::Looking;
        }
        self.in_background(ctx, || {
            News::Update((|| {
                if let Some(r) = update::ready() {
                    return Ok(Some(r.version));
                }
                let Some(new) = update::check()? else { return Ok(None) };
                update::download(&new, &AtomicU64::new(0))?;
                Ok(Some(new.version))
            })())
        });
    }

    fn hear(&mut self, time: f64) {
        while let Ok(n) = self.news.try_recv() {
            match n {
                News::Claude(state, result) => {
                    (self.claude, self.claude_known) = (state, true);
                    if let Some(r) = result {
                        self.claude_busy = false;
                        if r.is_ok() && self.claude.on() {
                            self.say("Claude is connected. Start a new chat there and paste your sentence.", false, time);
                        }
                        self.claude_said = Some(r);
                    }
                }
                News::Scenes(s) => self.scenes = s,
                News::Update(r) => {
                    let asked = self.newer == Newer::Looking;
                    self.newer = match r {
                        Ok(Some(v)) => Newer::Ready(v),
                        Ok(None) if asked => Newer::Newest,
                        Err(e) if asked => Newer::Problem(e),
                        Err(e) => {
                            pc::log(&format!("update: {e}"));
                            Newer::No
                        }
                        Ok(None) => Newer::No,
                    };
                }
                News::Chosen(Some(f)) => {
                    self.wants.push(Want::Import(f));
                    self.open(Some(Desk::Scene));
                }
                News::Folder(Some(f)) => {
                    let ready = std::fs::create_dir_all(f.join("scenes")).map_err(|e| e.to_string());
                    self.settings.project = Some(f.clone());
                    match ready.and_then(|_| self.settings.save()) {
                        Ok(()) => self.wants.push(Want::Project(f)),
                        Err(e) => self.say(&format!("That folder can't be used: {e}"), true, time),
                    }
                }
                News::Chosen(None) | News::Folder(None) => {}
            }
        }
    }

    pub fn say(&mut self, words: &str, bad: bool, time: f64) {
        self.note = Some(Note { words: words.into(), bad, until: time + if bad { 9.0 } else { 5.0 } });
    }

    /// Show an editor, or the home page.
    pub fn open(&mut self, desk: Option<Desk>) {
        (self.desk, self.watching, self.asking) = (desk, false, false);
        self.find.clear();
    }

    /// The colours that are chosen, or those of Windows.
    pub fn colours(&self) -> Palette {
        self.colours
    }

    /// Nothing moves here by itself, so the window only has to be painted when something happens.
    pub fn calm(&self) -> bool {
        self.desk.is_none_or(Desk::flat)
    }

    fn sentence(&self) -> String {
        self.own.clone().unwrap_or_else(|| themes::sentence(self.dials[0], self.dials[1], self.dials[2]))
    }

    fn act(&mut self, ui: &Ui, what: Do) {
        let time = ui.input(|i| i.time);
        let ctx = ui.ctx().clone();
        match what {
            Do::Go(p) => {
                (self.watching, self.desk, self.asking) = (false, None, false);
                self.find.clear();
                self.menu = true;
                if p == Page::Settings && !self.demo {
                    self.scripts = pc::scripts_allowed();
                }
                if self.page != p {
                    (self.page, self.page_since) = (p, time);
                }
                self.look_around(&ctx);
            }
            Do::Notes => {
                self.to_notes = true;
                self.act(ui, Do::Go(Page::Settings));
            }
            Do::Watch => {
                (self.watching, self.desk, self.asking) = (true, None, false);
                self.look_around(&ctx);
            }
            Do::Desk(d) => self.open(Some(d)),
            Do::Want(mut w) => {
                if let Want::Game { plain, .. } = &mut w {
                    *plain = self.plain();
                }
                self.open(match w {
                    Want::NewCharacter => Some(Desk::Characters),
                    _ => Some(Desk::Scene),
                });
                self.wants.push(w);
            }
            Do::Import => self.in_background(&ctx, || News::Chosen(pc::choose_model())),
            Do::Folder => self.in_background(&ctx, || News::Folder(pc::choose_folder())),
            Do::Sentence(s) => {
                (self.own, self.watching, self.desk) = (Some(s), false, None);
                self.find.clear();
            }
            Do::Look(id, name) => {
                self.shows = Some(id);
                self.own = Some(format!("Give my scene the {} look and keep everything where it is.", name.to_lowercase()));
                self.find.clear();
            }
            Do::Job(i) => {
                (self.dials[0], self.own) = (i, None);
                self.find.clear();
            }
            Do::Theme(i) => {
                (self.dials[1], self.own, self.shows, self.page) = (i, None, None, Page::Ask);
                self.find.clear();
            }
            Do::Connect => {
                self.claude_card = true;
                if self.claude_busy || self.demo || self.claude == claude::State::default() {
                    return self.look_around(&ctx);
                }
                (self.claude_busy, self.claude_said) = (true, None);
                self.in_background(&ctx, || {
                    let (s, r) = claude::connect();
                    News::Claude(s, Some(r))
                });
            }
            Do::Search => {
                (self.menu, self.watching, self.desk) = (true, false, None);
                ctx.memory_mut(|m| m.request_focus(Id::unique("find")));
            }
        }
    }
}

/// Only the picture of a switch.
fn toggle(ui: &Ui, c: &Palette, at: Pos2, name: &str, on: bool) -> Rect {
    let on = ui.ctx().animate_bool_with_time(ui.scope_id().with(name), on, 0.15);
    let way = Rect::from_center_size(at, vec2(42.0, 24.0));
    ui.painter().rect_filled(way, look::round(12.0), look::mix(c.dots, ORANGE, on));
    ui.painter().circle_filled(pos2(way.left() + 12.0 + 18.0 * on, way.center().y), 9.0, Color32::WHITE);
    way
}

fn scene(name: &str, play: bool) -> Do {
    Do::Want(Want::Scene { name: name.into(), play })
}
fn game(id: &str, play: bool) -> Do {
    let id = GAMES.iter().map(|g| g.id).chain(["blank"]).find(|g| *g == id).unwrap_or("blank");
    Do::Want(Want::Game { id, play, plain: false })
}

impl View for Home {
    fn ui(&mut self, ui: &mut Ui, asks: &mut Asks) {
        self.show(ui, asks, &mut |_, _, _, _| {});
    }
}

impl Home {
    /// Paint the whole window. `editor` gets the place for the open editor, and beside our name for its own buttons.
    pub fn show(&mut self, ui: &mut Ui, asks: &mut Asks, editor: &mut dyn FnMut(&mut Ui, Desk, Rect, Rect)) {
        let time = ui.input(|i| i.time);
        let ctx = ui.ctx().clone();
        if !self.begun {
            self.begun = true;
            self.begin(&ctx);
        }
        if self.looked.is_some_and(|l| l.elapsed() > update::EVERY) {
            self.look_for_update(&ctx, false);
        }
        self.hear(time);
        let dark = match self.settings.light {
            Light::Auto => ctx.system_theme() == Some(egui::Theme::Dark),
            l => l == Light::Dark,
        };
        self.colours = if dark { look::DARK } else { look::LIGHT };
        let c = self.colours;
        look::recolour(&ctx, &c);
        if let Some(w) = &self.watcher {
            w.look(self.watching && ui.input(|i| i.focused));
        }

        let all = ui.max_rect();
        let p = ui.painter().clone();
        look::ground(&p, &c, all, pos2(all.right(), all.top() + all.height() * 0.46), 560.0);
        // Under everything else, so buttons on it still work.
        let strip = Rect::from_min_max(pos2(all.left() + RAIL, all.top()), pos2(all.right(), all.top() + 92.0));
        let drag = ui.interact(strip, ui.scope_id().with("strip"), Sense::click_and_drag());
        asks.drag |= drag.drag_started();
        asks.maximise |= drag.double_clicked();
        if self.updated.is_some() {
            self.whats_new(ui);
        }
        ui.input(|i| i.modifiers.command && i.key_pressed(Key::K)).then(|| self.act(ui, Do::Search));

        let mut wish = None;
        if let Some(d) = self.desk {
            let right = Rect::from_min_max(pos2(all.left() + RAIL + 20.0, all.top()), pos2(all.right() - 20.0, all.bottom()));
            let end = self.top(ui, right, asks, &mut wish);
            let head = Rect::from_min_max(pos2(right.left(), right.top() + 18.0), pos2(end, right.top() + 66.0));
            let body = Rect::from_min_max(pos2(right.left(), head.bottom() + 14.0), pos2(right.right(), all.bottom() - 20.0));
            ui.push_id(d as usize, |ui| editor(ui, d, body, head));
            self.rail(ui, Rect::from_min_size(all.min, vec2(RAIL, all.height())), &mut wish);
            self.note(ui, pos2(body.center().x, body.bottom() - 104.0), time);
            if let Some(w) = wish {
                self.act(ui, w);
            }
            return;
        }
        let open = ctx.animate_bool_with_time_and_easing(ui.scope_id().with("menu"), self.menu && !self.watching, 0.28, egui::emath::easing::cubic_in_out);
        if open > 0.01 {
            let r = Rect::from_min_size(pos2(all.left() + RAIL + 20.0 - (1.0 - open) * 560.0, all.top() + 34.0), vec2(520.0, all.height() - 68.0));
            self.menu(ui, r, time, &mut wish);
        }
        let left = all.left() + RAIL + 20.0 + open * 560.0 + (1.0 - open) * 14.0;
        let right = Rect::from_min_max(pos2(left, all.top()), pos2(all.right() - 34.0, all.bottom()));
        if self.watching {
            self.watch(ui, right, time, &mut wish);
        } else {
            self.make(ui, right, time, &mut wish);
        }
        self.rail(ui, Rect::from_min_size(all.min, vec2(RAIL, all.height())), &mut wish);
        self.top(ui, right, asks, &mut wish);
        self.note(ui, pos2(right.center().x, all.bottom() - 26.0), time);
        if let Some(w) = wish {
            self.act(ui, w);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if self.claude_card {
                self.claude_card = false;
            } else if !self.find.is_empty() {
                self.find.clear();
            } else if self.watching {
                self.watching = false;
            } else if self.page != Page::Ask {
                self.act(ui, Do::Go(Page::Ask));
            }
        }
    }

    /// What to ask an AI tool for in the open editor.
    fn ask_card(&mut self, ui: &mut Ui, d: Desk, at: Pos2) {
        let c = self.colours;
        let t = d.tool();
        let width = 430.0;
        let layer = egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with("asking"));
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(ui.max_rect()), |ui| {
            let p = ui.painter().clone();
            let all: Vec<_> = t.asks.iter().map(|a| look::galley(&p, a, 16.0, 450.0, c.ink, width - 118.0)).collect();
            let height = 92.0 + all.iter().map(|g| g.size().y + 36.0).sum::<f32>() + 14.0;
            let r = Rect::from_min_size(pos2(at.x - width, at.y), vec2(width, height));
            ui.interact(r, ui.scope_id().with("ask card"), Sense::click());
            look::shadow(&p, &c, r, 32.0, 24, 80, 0.2);
            p.rect_filled(r, look::round(32.0), c.panel);
            look::text(&p, r.min + vec2(26.0, 22.0), Align2::LEFT_TOP, "Or let your AI do it", 20.0, 600.0, c.ink);
            look::text(&p, r.min + vec2(26.0, 52.0), Align2::LEFT_TOP, "Press a sentence to copy it, then paste it to Claude.", 15.0, 400.0, c.muted);
            let mut y = r.top() + 88.0;
            for (a, g) in t.asks.iter().zip(all) {
                let q = Rect::from_min_size(pos2(r.left() + 16.0, y), vec2(width - 32.0, g.size().y + 28.0));
                let hit = look::tap(ui, a, q);
                p.rect_filled(q, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &hit)));
                p.galley(q.min + vec2(18.0, 14.0), g, c.ink);
                look::icon(&p, icon::COPY, pos2(q.right() - 28.0, q.center().y), 18.0, 1.8, c.muted);
                look::focus(&p, &hit, q, 18.0);
                if hit.clicked() {
                    ui.ctx().copy_text(a.to_string());
                    self.asking = false;
                    self.say("Copied. Paste it to your AI, and watch it work under AI tests.", false, ui.input(|i| i.time));
                }
                y = q.bottom() + 8.0;
            }
            let away = ui.input(|i| i.key_pressed(Key::Escape) || i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !r.contains(m) && m.y > at.y));
            self.asking &= !away;
        });
    }
}

impl Home {
    fn rail(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        p.rect_filled(r, 0.0, c.panel);
        let x = r.center().x;
        look::mark(&p, pos2(x, r.top() + 46.0), 44.0, c.ink);
        let at = pos2(x, r.top() + 136.0);
        look::glow(&p.with_clip_rect(r), at, 78.0, ORANGE, if c.dark { 0.5 } else { 0.42 });
        p.circle_filled(at, 45.0, c.panel);
        look::dashed_ring(&p, at, 45.0, Stroke::new(1.5, Color32::from_rgb(0x77, 0x77, 0x7c)));
        let home = !self.watching && self.desk.is_none();
        let open = self.menu && home;
        let a = look::tap(ui, if !home { "Home" } else if open { "Close the menu" } else { "Open the menu" }, Rect::from_center_size(at, Vec2::splat(76.0)));
        p.circle_filled(at, 38.0, look::mix(c.tile, Color32::from_gray(0x44), look::lit(ui, &a) * 0.5));
        // The plus turns into an X.
        let t = ui.ctx().animate_bool_with_time(ui.scope_id().with("cross"), open, 0.2) * std::f32::consts::FRAC_PI_4;
        for q in [0.0, std::f32::consts::FRAC_PI_2] {
            let d = Vec2::angled(t + q) * 10.0;
            p.line_segment([at - d, at + d], Stroke::new(2.0, HOT));
        }
        look::focus(&p, &a, Rect::from_center_size(at, Vec2::splat(76.0)), 38.0);
        if a.clicked() {
            if !home {
                *wish = Some(Do::Go(Page::Ask));
            } else {
                self.menu = !self.menu;
            }
        }
        // They move closer together when there are many.
        let first = r.top() + 198.0;
        let step = ((r.bottom() - 76.0 - first) / TOOLS.len() as f32).min(76.0);
        let up = ((66.0 - step) * 0.4).clamp(0.0, 3.0);
        for (i, t) in TOOLS.iter().enumerate() {
            let q = Rect::from_center_size(pos2(x, first + (i as f32 + 0.5) * step), vec2(108.0, step - 8.0));
            let desk = Desk::ALL.get(i).copied();
            let on = if desk.is_none() { self.watching } else { self.desk == desk };
            let a = look::tap(ui, t.name, q);
            let lit = look::lit(ui, &a);
            p.rect_filled(q, look::round(18.0), if on { c.fill } else { c.fill.gamma_multiply(lit) });
            let ink = if on { ORANGE } else { c.ink };
            if step < 52.0 {
                // In a low window the name stands beside its icon.
                look::icon(&p, t.icon, pos2(q.left() + 15.0, q.center().y), 18.0, 1.7, ink);
                look::short(&p, pos2(q.left() + 31.0, q.center().y), t.name, 13.5, 400.0, c.ink, q.width() - 33.0);
            } else {
                look::icon(&p, t.icon, pos2(x, q.center().y - 11.0 - up * 0.3), 22.0, 1.7, ink);
                look::text(&p, pos2(x, q.center().y + 16.0 - up), Align2::CENTER_CENTER, t.name, 14.0, 400.0, c.ink);
            }
            look::focus(&p, &a, q, 18.0);
            if a.clicked() {
                *wish = Some(desk.map_or(Do::Watch, Do::Desk));
            }
        }
        let y = r.bottom() - 42.0;
        let (words, path) = if c.dark { ("Light colours", icon::SUN) } else { ("Dark colours", icon::MOON) };
        if look::round_button(ui, &c, words, pos2(x - 26.0, y), 42.0, path, None).on_hover_text(words).clicked() {
            self.settings.light = if c.dark { Light::Light } else { Light::Dark };
            self.keep();
        }
        let on = self.page == Page::Settings && open;
        if look::round_button(ui, &c, "Settings", pos2(x + 26.0, y), 42.0, icon::GEAR, on.then_some(c.fill)).on_hover_text("Settings").clicked() {
            *wish = Some(Do::Go(Page::Settings));
        }
    }

    /// The person has unticked realistic materials for new games.
    pub fn plain(&self) -> bool {
        !self.settings.realistic
    }

    fn keep(&mut self) {
        if !self.demo
            && let Err(e) = self.settings.save()
        {
            pc::log(&e);
        }
    }

    /// Gives back where the things at the right begin.
    fn top(&mut self, ui: &mut Ui, r: Rect, asks: &mut Asks, wish: &mut Option<Do>) -> f32 {
        let (p, c) = (ui.painter().clone(), self.colours);
        // Editors need the room, so there it is a little higher and without our name.
        let y = r.top() + if self.desk.is_some() { 42.0 } else { 56.0 };
        let mut x = r.right() - 14.0;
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
        let mut below = Rect::NOTHING;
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
                    self.claude_card = !self.claude_card;
                }
                below = q;
            } else {
                let words = if self.claude_busy { "Connecting..." } else { "Connect to Claude" };
                let (a, q) = look::pill(ui, &c, pos2(x, y - 21.0), true, 42.0, Kind::Hot, Some(icon::PLUG), words);
                if a.clicked() {
                    *wish = Some(Do::Connect);
                }
                below = q;
            }
            x = below.left() - 12.0;
        }
        if let Newer::Ready(v) = &self.newer {
            let float = Palette { fill: c.panel, ..c };
            let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, if self.claude.on() { Kind::Hot } else { Kind::Plain }, Some(icon::DOWNLOAD), "Update");
            let a = a.on_hover_text(format!("Railshot {v} is ready"));
            if a.clicked() && !self.demo {
                match update::open_screen() {
                    Ok(()) => asks.close = true,
                    Err(e) => self.say(&e, true, ui.input(|i| i.time)),
                }
            }
            x = q.left() - 12.0;
        }
        if let Some(d) = self.desk {
            let float = Palette { fill: c.panel, ..c };
            let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, Kind::Plain, Some(icon::SPARK), "Ask AI");
            if a.on_hover_text("Sentences for your AI tool").clicked() {
                self.asking = !self.asking;
            }
            x = q.left() - 12.0;
            if self.asking {
                self.ask_card(ui, d, pos2(q.right().max(r.left() + 440.0), q.bottom() + 12.0));
            }
        }
        if let Some(g) = &self.game {
            let float = Palette { fill: c.panel, ..c };
            let (a, q) = look::pill(ui, &float, pos2(x, y - 21.0), true, 42.0, Kind::Plain, Some(icon::DOWNLOAD), "Export");
            if a.on_hover_text("Make a program of your game, for friends or for Steam").clicked() {
                *wish = Some(Do::Want(Want::Export));
            }
            let (a, q) = look::pill(ui, &c, pos2(q.left() - 8.0, y - 21.0), true, 42.0, Kind::Main, Some(icon::PLAY), "Play");
            if a.on_hover_text(format!("Play {g} (F1)")).clicked() {
                *wish = Some(Do::Want(Want::Play));
            }
            x = q.left() - 12.0;
        }
        // Our name gives way to buttons. The R stands at the left anyway.
        if self.desk.is_none() && x - r.left() > 170.0 {
            look::logo(&p, pos2(r.left(), y), 26.0, c.dark);
        }
        if self.claude_card && self.claude_known {
            self.claude_details(ui, pos2(r.right(), below.bottom() + 12.0), wish);
        }
        x
    }

    /// What of Claude's is here, and what is connected.
    fn claude_details(&mut self, ui: &mut Ui, at: Pos2, wish: &mut Option<Do>) {
        use claude::Link;
        let c = self.colours;
        let missing = self.claude == claude::State::default();
        let failed = self.claude_said.as_ref().and_then(|r| r.as_ref().err()).cloned();
        let (title, about) = if missing {
            ("Claude isn't on this PC yet", "Get the Claude app or Claude Code, then press Connect. Both can build games in Railshot.")
        } else if self.claude_busy {
            ("Connecting...", "This takes a moment.")
        } else if self.claude.complete() {
            ("Claude is connected", "Start a new chat in Claude, paste your sentence, and watch it work here. Close the Claude app fully once if it was open.")
        } else {
            ("Connect Claude", "One press, and Claude can build, change and test your game.")
        };
        let width = 400.0;
        let layer = egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with("claude"));
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(ui.max_rect()), |ui| {
            let p = ui.painter().clone();
            let g = look::galley(&p, about, 15.0, 400.0, c.muted, width - 52.0);
            let bad = failed.as_ref().map(|e| look::galley(&p, e, 14.0, 400.0, c.ink, width - 52.0));
            let rows = if missing { 0.0 } else { 2.0 };
            let height = 26.0 + 30.0 + g.size().y + 14.0 + rows * 58.0 + bad.as_ref().map_or(0.0, |b| b.size().y + 14.0) + 48.0 + 14.0 + 22.0 + 24.0;
            let r = Rect::from_min_size(pos2(at.x - width, at.y), vec2(width, height));
            let body = ui.interact(r, ui.scope_id().with("card"), Sense::click());
            look::shadow(&p, &c, r, 32.0, 24, 80, 0.2);
            p.rect_filled(r, look::round(32.0), c.panel);
            let x = r.left() + 26.0;
            let mut y = look::text(&p, pos2(x, r.top() + 24.0), Align2::LEFT_TOP, title, 20.0, 600.0, c.ink).bottom() + 4.0;
            p.galley(pos2(x, y), g.clone(), c.muted);
            y += g.size().y + 14.0;
            if !missing {
                for (name, link) in [("Claude Code", self.claude.code), ("Claude app", self.claude.desktop)] {
                    let q = Rect::from_min_size(pos2(x - 6.0, y), vec2(width - 40.0, 50.0));
                    p.rect_filled(q, look::round(16.0), c.fill);
                    let (words, color) = match link {
                        Link::On => ("Connected", if c.dark { Color32::from_rgb(0x3a, 0xc9, 0x7a) } else { Color32::from_rgb(0x14, 0x7a, 0x42) }),
                        Link::Off => ("Not connected", c.muted),
                        Link::Missing => ("Not on this PC", c.muted),
                    };
                    look::text(&p, pos2(q.left() + 18.0, q.center().y), Align2::LEFT_CENTER, name, 16.0, 500.0, c.ink);
                    look::text(&p, pos2(q.right() - 18.0, q.center().y), Align2::RIGHT_CENTER, words, 14.0, 400.0, color);
                    y += 58.0;
                }
            }
            if let Some(b) = bad {
                let h = b.size().y;
                p.galley(pos2(x, y), b, c.ink);
                y += h + 14.0;
            }
            if missing {
                let (get, q) = look::pill(ui, &c, pos2(x, y), false, 48.0, Kind::Hot, Some(icon::DOWNLOAD), "Get Claude");
                if get.clicked() {
                    pc::show("https://claude.com/download");
                }
                if look::pill(ui, &c, pos2(q.right() + 10.0, y), false, 48.0, Kind::Plain, None, "Look again").0.clicked() {
                    *wish = Some(Do::Connect);
                }
            } else if self.claude.complete() {
                if look::pill(ui, &c, pos2(x, y), false, 48.0, Kind::Plain, None, "Disconnect").0.clicked() && !self.demo {
                    (self.claude_busy, self.claude_said) = (true, None);
                    self.in_background(ui.ctx(), || {
                        let (s, r) = claude::disconnect();
                        News::Claude(s, Some(r))
                    });
                }
            } else if look::pill(ui, &c, pos2(x, y), false, 48.0, Kind::Hot, Some(icon::PLUG), "Connect").0.clicked() {
                *wish = Some(Do::Connect);
            }
            y += 62.0;
            let q = Rect::from_min_size(pos2(x, y), vec2(width - 52.0, 22.0));
            let a = look::tap(ui, "Copy the settings for another AI tool", q);
            look::text(&p, q.left_center(), Align2::LEFT_CENTER, "Copy the settings for another AI tool", 14.0, 400.0, look::mix(c.muted, c.ink, look::lit(ui, &a)));
            look::focus(&p, &a, q, 6.0);
            if a.clicked() {
                ui.ctx().copy_text(claude::for_others());
                self.say("Copied. Paste it into the MCP settings of your AI tool.", false, ui.input(|i| i.time));
            }
            // A press anywhere else closes it.
            let away = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !r.contains(m) && m.y > at.y));
            if away && !body.hovered() {
                self.claude_card = false;
            }
        });
    }

    fn note(&mut self, ui: &Ui, at: Pos2, time: f64) {
        let c = self.colours;
        let Some(n) = &self.note else { return };
        if time > n.until {
            self.note = None;
            return;
        }
        if n.until.is_finite() {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((n.until - time).max(0.01) + 0.01));
        }
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("note")));
        let ink = if c.dark { c.tile } else { Color32::WHITE };
        let g = look::galley(&p, &n.words, 16.0, 500.0, ink, 560.0);
        let r = Rect::from_center_size(pos2(at.x, at.y - g.size().y * 0.5 - 14.0), g.size() + vec2(74.0, 30.0));
        look::shadow(&p, &c, r, 26.0, 14, 40, 0.3);
        p.rect_filled(r, look::round(26.0), if c.dark { c.ink } else { c.tile });
        let dot = pos2(r.left() + 28.0, r.center().y);
        if n.until.is_infinite() {
            look::arc(&p, dot, 8.0, (time * 0.9).fract() as f32, 0.7, Stroke::new(2.5, ORANGE));
            ui.ctx().request_repaint();
        } else {
            look::icon(&p, if n.bad { icon::WRENCH } else { icon::CHECK }, dot, 18.0, 2.2, if c.dark { ORANGE } else { HOT });
        }
        p.galley(pos2(r.left() + 48.0, r.center().y - g.size().y * 0.5), g, ink);
    }
}

// The menu.
impl Home {
    fn menu(&mut self, ui: &mut Ui, r: Rect, time: f64, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        look::panel(&p, &c, r, 38.0);
        let q = Rect::from_min_size(r.min + Vec2::splat(18.0), vec2(r.width() - 36.0, 62.0));
        self.search_field(ui, q);
        let inside = Rect::from_min_max(pos2(q.left(), q.bottom()), pos2(q.right(), r.bottom() - 18.0));
        if !self.find.trim().is_empty() {
            return self.results(ui, inside, wish);
        }
        let come = (((time - self.page_since) / 0.22) as f32).clamp(0.0, 1.0);
        if come < 1.0 {
            ui.ctx().request_repaint();
        }
        let inside = inside.translate(vec2((1.0 - come) * (1.0 - come) * 24.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            ui.set_opacity(come);
            match self.page {
                Page::Ask => self.ask_page(ui, inside, wish),
                Page::Games => self.games_page(ui, inside, wish),
                Page::Scenes => self.scenes_page(ui, inside, wish),
                Page::Settings => self.settings_page(ui, inside, wish),
            }
        });
    }

    fn search_field(&mut self, ui: &mut Ui, r: Rect) {
        let (p, c) = (ui.painter().clone(), self.colours);
        p.rect_filled(r, look::round(24.0), c.fill);
        look::icon(&p, icon::SEARCH, pos2(r.left() + 31.0, r.center().y), 22.0, 1.7, c.muted);
        let field = Rect::from_min_max(pos2(r.left() + 56.0, r.top() + 18.0), pos2(r.right() - 96.0, r.bottom() - 10.0));
        let ink = c.ink;
        let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| ui.painter().layout_job(look::job(t.as_str(), 18.0, 400.0, ink, f32::INFINITY));
        let edit = egui::TextEdit::singleline(&mut self.find).id(Id::unique("find")).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).layouter(&mut lay);
        let a = ui.put(field, edit);
        if self.find.is_empty() {
            look::text(&p, pos2(field.left(), r.center().y), Align2::LEFT_CENTER, "Make or find anything", 18.0, 400.0, c.muted);
        }
        if a.changed() {
            self.chosen = 0;
        }
        if a.has_focus() {
            p.rect_stroke(r, look::round(24.0), Stroke::new(2.0, ORANGE), egui::StrokeKind::Inside);
        }
        if self.find.is_empty() {
            let k = Rect::from_center_size(pos2(r.right() - 50.0, r.center().y), vec2(66.0, 32.0));
            p.rect_filled(k, look::round(16.0), c.panel);
            look::text(&p, k.center(), Align2::CENTER_CENTER, "Ctrl K", 14.0, 400.0, c.muted);
        } else if look::round_button(ui, &c, "Clear", pos2(r.right() - 34.0, r.center().y), 34.0, icon::CLOSE, None).clicked() {
            self.find.clear();
        }
    }

    /// A row with a black tile, a name and a line about it.
    fn row(&self, ui: &Ui, r: Rect, path: &str, name: &str, about: &str, on: bool) -> bool {
        let (p, c) = (ui.painter(), self.colours);
        let a = look::tap(ui, name, r);
        let lit = look::lit(ui, &a);
        p.rect_filled(r, look::round(20.0), if on { look::hover(&c, c.fill, lit) } else { c.fill.gamma_multiply(lit) });
        let side = (r.height() - 12.0).min(50.0);
        look::tile(p, &c, Rect::from_center_size(pos2(r.left() + 12.0 + side * 0.5, r.center().y), Vec2::splat(side)), path, if on || lit > 0.5 { HOT } else { Color32::WHITE });
        let (x, room) = (r.left() + 28.0 + side, r.width() - side - 44.0);
        if about.is_empty() {
            look::short(p, pos2(x, r.center().y), name, 17.0, 500.0, c.ink, room);
        } else {
            look::short(p, pos2(x, r.center().y - 11.0), name, 18.0, 500.0, c.ink, room);
            look::short(p, pos2(x, r.center().y + 13.0), about, 14.0, 400.0, c.muted, room);
        }
        look::focus(p, &a, r, 20.0);
        a.clicked()
    }

    fn ask_page(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        look::text(&p, pos2(r.left() + 12.0, r.top() + 18.0), Align2::LEFT_TOP, "Ask your AI for", 15.0, 400.0, c.muted);
        let (top, bottom) = (r.top() + 46.0, r.bottom() - 124.0 - 26.0);
        let height = (bottom - top + 4.0) / JOBS.len() as f32;
        for (i, j) in JOBS.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), top + i as f32 * height), vec2(r.width(), height - 4.0));
            if self.row(ui, q, j.icon, j.name, j.about, i == self.dials[0] && self.own.is_none()) {
                *wish = Some(Do::Job(i));
            }
        }
        look::dashes(&p, pos2(r.left() + 12.0, bottom + 13.0), pos2(r.right() - 12.0, bottom + 13.0), Stroke::new(2.0, c.dots));
        let tiles = [
            ("Empty scene", icon::PLUS, game("blank", false)),
            ("Starter games", icon::GAMES, Do::Go(Page::Games)),
            ("Import a model", icon::IMPORT, Do::Import),
            ("Open a scene", icon::FOLDER, Do::Go(Page::Scenes)),
        ];
        let width = (r.width() - 8.0) / 2.0;
        for (i, (name, path, what)) in tiles.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + (i % 2) as f32 * (width + 8.0), r.bottom() - 124.0 + (i / 2) as f32 * 66.0), vec2(width, 58.0));
            if self.small_tile(ui, q, path, name) {
                *wish = Some(what);
            }
        }
    }

    fn small_tile(&self, ui: &Ui, q: Rect, path: &str, name: &str) -> bool {
        let (p, c) = (ui.painter(), self.colours);
        let a = look::tap(ui, name, q);
        p.rect_filled(q, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &a)));
        look::icon(p, path, pos2(q.left() + 26.0, q.center().y), 20.0, 1.7, c.ink);
        look::text(p, pos2(q.left() + 48.0, q.center().y), Align2::LEFT_CENTER, name, 16.0, 500.0, c.ink);
        look::focus(p, &a, q, 18.0);
        a.clicked()
    }

    /// The way back and the name of a page. Gives back where its content starts.
    fn head(&self, ui: &Ui, r: Rect, name: &str, about: &str, wish: &mut Option<Do>) -> f32 {
        let (p, c) = (ui.painter(), self.colours);
        let y = r.top() + 40.0;
        if look::round_button(ui, &c, "Back", pos2(r.left() + 24.0, y), 44.0, icon::LEFT, Some(c.panel)).clicked() {
            *wish = Some(Do::Go(Page::Ask));
        }
        let t = look::text(p, pos2(r.left() + 62.0, y), Align2::LEFT_CENTER, name, 24.0, 600.0, c.ink);
        if about.is_empty() {
            return t.bottom() + 16.0;
        }
        look::lines(p, pos2(r.left() + 12.0, y + 34.0), Align2::LEFT_TOP, about, 15.0, 400.0, c.muted, r.width() - 24.0).bottom() + 14.0
    }

    fn small_head(&self, ui: &Ui, r: Rect, y: f32, words: &str) -> f32 {
        look::text(ui.painter(), pos2(r.left() + 12.0, y), Align2::LEFT_TOP, words, 15.0, 400.0, self.colours.muted).bottom() + 8.0
    }

    /// Pictures with names, in columns. With `edit`, each has a second button for that.
    fn cards(&self, ui: &mut Ui, r: Rect, all: &[(&'static str, &'static str)], columns: usize, press: impl Fn(&'static str, &'static str) -> Do, edit: Option<fn(&str) -> Do>, wish: &mut Option<Do>) {
        let c = self.colours;
        let gap = 10.0;
        let width = (r.width() - gap * (columns - 1) as f32) / columns as f32;
        let picture = width * 0.5625;
        let line = if edit.is_some() { 46.0 } else { 34.0 };
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let rows = all.len().div_ceil(columns);
                let (whole, _) = ui.allocate_exact_size(vec2(r.width(), rows as f32 * (picture + line)), Sense::hover());
                for (i, (id, name)) in all.iter().enumerate() {
                    let at = whole.min + vec2((i % columns) as f32 * (width + gap), (i / columns) as f32 * (picture + line));
                    let q = Rect::from_min_size(at, vec2(width, picture));
                    if !ui.is_rect_visible(q.expand(line)) {
                        continue;
                    }
                    let a = look::tap(ui, name, q);
                    let p = ui.painter();
                    let lit = look::lit(ui, &a);
                    p.rect_filled(q, look::round(18.0), c.fill);
                    if let Some(t) = look::theme_picture(ui.ctx(), id) {
                        look::picture(p, t, q, 18.0, Color32::WHITE);
                    }
                    let on = self.shows == Some(*id);
                    if on || lit > 0.0 {
                        p.rect_stroke(q, look::round(18.0), Stroke::new(3.0, ORANGE.gamma_multiply(if on { 1.0 } else { lit })), egui::StrokeKind::Inside);
                    }
                    look::focus(p, &a, q, 18.0);
                    if edit.is_some() && lit > 0.0 {
                        p.circle_filled(q.center(), 24.0, c.tile.gamma_multiply(0.85 * lit));
                        look::icon(p, icon::PLAY, q.center() + vec2(1.0, 0.0), 22.0, 2.0, HOT.gamma_multiply(lit));
                    }
                    if a.clicked() {
                        *wish = Some(press(id, name));
                    }
                    let y = q.bottom() + if edit.is_some() { 20.0 } else { 14.0 };
                    look::short(p, pos2(q.left() + 6.0, y), name, if edit.is_some() { 16.0 } else { 14.0 }, 500.0, c.ink, width - if edit.is_some() { 74.0 } else { 6.0 });
                    if let Some(edit) = edit {
                        let e = Rect::from_min_size(pos2(q.right() - 60.0, y - 14.0), vec2(58.0, 28.0));
                        let a = look::tap(ui, &format!("Edit {name}"), e);
                        p.rect_filled(e, look::round(14.0), look::hover(&c, c.fill, look::lit(ui, &a)));
                        look::text(p, e.center(), Align2::CENTER_CENTER, "Edit", 14.0, 500.0, c.ink);
                        look::focus(p, &a, e, 14.0);
                        if a.clicked() {
                            *wish = Some(edit(id));
                        }
                    }
                }
            });
        });
    }

    fn games_page(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let y = self.head(ui, r, "Starter games", "Small games that already play. Press a picture to play it, or change it and make it yours.", wish);
        let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 50.0));
        let (p, c) = (ui.painter().clone(), self.colours);
        let a = look::tap(ui, "Realistic materials", row);
        p.rect_filled(row, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &a)));
        look::text(&p, pos2(row.left() + 18.0, row.center().y - 9.0), Align2::LEFT_CENTER, "Realistic materials (PBR)", 15.0, 500.0, c.ink);
        look::short(&p, pos2(row.left() + 18.0, row.center().y + 10.0), "New games start with real roughness, metal and bumps", 13.0, 400.0, c.muted, row.width() - 90.0);
        toggle(ui, &c, pos2(row.right() - 36.0, row.center().y), "realistic", self.settings.realistic);
        look::focus(&p, &a, row, 18.0);
        if a.clicked() {
            self.settings.realistic = !self.settings.realistic;
            self.keep();
        }
        let y = row.bottom() + 12.0;
        let all: Vec<(&str, &str)> = GAMES.iter().map(|g| (g.id, g.name)).collect();
        self.cards(ui, Rect::from_min_max(pos2(r.left(), y), r.max), &all, 2, |id, _| game(id, true), Some(|id| game(id, false)), wish);
    }

    fn scenes_page(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let c = self.colours;
        let y = self.head(ui, r, "Open a scene", "Press one to open it in the editor, or the triangle to play it.", wish);
        let area = Rect::from_min_max(pos2(r.left(), y), r.max);
        if self.scenes.is_empty() {
            look::lines(ui.painter(), pos2(area.left() + 12.0, area.top()), Align2::LEFT_TOP, "There is no scene in this project yet. Start with an empty one or a starter game, and save it.", 16.0, 400.0, c.ink, area.width() - 24.0);
            return;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 66.0 - ui.spacing().item_spacing.y, self.scenes.len(), |ui, range| {
                let top = ui.max_rect().min;
                for (n, i) in range.clone().enumerate() {
                    let name = &self.scenes[i];
                    let q = Rect::from_min_size(pos2(area.left(), top.y + n as f32 * 66.0), vec2(area.width() - 8.0, 60.0));
                    let a = look::tap(ui, name, q);
                    let p = ui.painter();
                    p.rect_filled(q, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &a)));
                    let t = Rect::from_min_size(q.min + vec2(8.0, 7.0), vec2(82.0, 46.0));
                    let known = themes::SCENES.into_iter().find(|id| id == name);
                    match known.and_then(|id| look::theme_picture(ui.ctx(), id)) {
                        Some(i) => look::picture(p, i, t, 12.0, Color32::WHITE),
                        None => {
                            p.rect_filled(t, look::round(12.0), c.tile);
                            look::icon(p, icon::SCENE, t.center(), 22.0, 1.7, Color32::WHITE);
                        }
                    }
                    look::short(p, pos2(t.right() + 16.0, q.center().y), &pc::title(name), 17.0, 500.0, c.ink, q.width() - 180.0);
                    look::focus(p, &a, q, 18.0);
                    let play = look::round_button(ui, &c, &format!("Play {name}"), pos2(q.right() - 34.0, q.center().y), 42.0, icon::PLAY, Some(c.panel));
                    if play.clicked() {
                        *wish = Some(scene(name, true));
                    } else if a.clicked() {
                        *wish = Some(scene(name, false));
                    }
                }
                ui.allocate_space(vec2(1.0, range.len() as f32 * 66.0));
            });
        });
    }

    fn settings_page(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let y = self.head(ui, r, "Settings", "", wish);
        let area = Rect::from_min_max(pos2(r.left(), y), r.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // The bar for scrolling gets a little room at the right.
                let r = Rect::from_min_size(ui.cursor().min, vec2(area.width() - 10.0, area.height()));
                let end = self.settings_list(ui, r, wish);
                ui.allocate_space(vec2(r.width(), end - r.top()));
            });
        });
    }

    /// Gives back where it ends.
    fn settings_list(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) -> f32 {
        let (p, c) = (ui.painter().clone(), self.colours);
        let mut y = r.top();
        y = self.small_head(ui, r, y, "Colours");
        let width = (r.width() - 16.0) / 3.0;
        for (i, (name, light, path)) in [("As Windows", Light::Auto, icon::GEAR), ("Light", Light::Light, icon::SUN), ("Dark", Light::Dark, icon::MOON)].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + i as f32 * (width + 8.0), y), vec2(width, 54.0));
            if self.small_tile(ui, q, path, name) {
                self.settings.light = light;
                self.keep();
            }
            if self.settings.light == light {
                p.rect_stroke(q, look::round(18.0), Stroke::new(2.0, ORANGE), egui::StrokeKind::Inside);
            }
        }
        y = self.small_head(ui, r, y + 78.0, "Your project");
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 118.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        let name = self.project.file_name().map_or_else(|| "Project".into(), |n| n.to_string_lossy().into_owned());
        look::short(&p, pos2(q.left() + 18.0, q.top() + 24.0), &name, 17.0, 500.0, c.ink, q.width() - 36.0);
        look::short(&p, pos2(q.left() + 18.0, q.top() + 46.0), &self.project.display().to_string(), 14.0, 400.0, c.muted, q.width() - 36.0);
        let card = Palette { fill: c.panel, ..c };
        let (a, b) = look::pill(ui, &card, pos2(q.left() + 14.0, q.bottom() - 50.0), false, 38.0, Kind::Plain, None, "Show the folder");
        if a.clicked() {
            pc::show(&self.project.display().to_string());
        }
        if look::pill(ui, &card, pos2(b.right() + 8.0, b.top()), false, 38.0, Kind::Plain, None, "Choose another one").0.clicked() {
            *wish = Some(Do::Folder);
        }
        y = self.small_head(ui, r, q.bottom() + 24.0, "Updates");
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 126.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        let installed = self.demo || pc::examples().is_some();
        let words = match &self.newer {
            _ if !installed => "This copy was built from the source, so it doesn't update itself.".into(),
            Newer::Looking => "Looking for a newer version...".into(),
            Newer::Ready(v) => format!("Version {v} is here. It goes in with the next start."),
            Newer::Problem(e) => format!("That didn't work: {e}"),
            Newer::Newest => "You have the newest version.".into(),
            Newer::No => "New versions come from GitHub and go in when you start Railshot.".into(),
        };
        look::text(&p, pos2(q.left() + 18.0, q.top() + 24.0), Align2::LEFT_CENTER, &format!("Railshot {}", pc::VERSION), 17.0, 500.0, c.ink);
        look::short(&p, pos2(q.left() + 18.0, q.top() + 48.0), &words, 14.0, 400.0, c.muted, q.width() - 36.0);
        if installed {
            let (a, b) = look::pill(ui, &card, pos2(q.left() + 14.0, q.bottom() - 52.0), false, 38.0, Kind::Plain, None, "Look now");
            if a.clicked() {
                self.look_for_update(ui.ctx(), true);
            }
            let s = Rect::from_min_size(pos2(b.right() + 20.0, b.top()), vec2(170.0, 38.0));
            if switch(ui, &c, s, "Update by itself", "By itself", self.settings.updates) {
                self.settings.updates = !self.settings.updates;
                self.keep();
            }
        }
        y = self.small_head(ui, r, q.bottom() + 24.0, "AI and Blender");
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 126.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        let words = "When this is on, scripts written by AI run in Blender, and they can open and change everything on this PC that you can.";
        look::lines(&p, pos2(q.left() + 18.0, q.top() + 16.0), Align2::LEFT_TOP, words, 14.0, 400.0, c.muted, q.width() - 36.0);
        let s = Rect::from_min_size(pos2(q.left() + 14.0, q.bottom() - 52.0), vec2(330.0_f32.min(q.width() - 28.0), 38.0));
        if switch(ui, &c, s, "Let AI make clothes with Blender", "Let AI make clothes with Blender", self.scripts) {
            let on = !self.scripts;
            match if self.demo { Ok(()) } else { pc::allow_scripts(on) } {
                Ok(()) => self.scripts = on,
                Err(e) => self.say(&e, true, ui.input(|i| i.time)),
            }
        }
        y = self.small_head(ui, r, q.bottom() + 24.0, "Clips of what AI changes");
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 144.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        let words = "When AI has changed your game and saved it, Railshot films it: how it was, and how it is now. It waits while you play. The oldest clips make room for new ones.";
        look::lines(&p, pos2(q.left() + 18.0, q.top() + 16.0), Align2::LEFT_TOP, words, 14.0, 400.0, c.muted, q.width() - 36.0);
        let s = Rect::from_min_size(pos2(q.left() + 14.0, q.bottom() - 52.0), vec2(150.0, 38.0));
        if switch(ui, &c, s, "Make clips of what AI changes", "Make clips", self.settings.clips) {
            self.settings.clips = !self.settings.clips;
            self.keep();
        }
        let mut x = s.right() + 20.0;
        for (space, name) in [(200, "200 MB"), (500, "500 MB"), (2000, "2 GB")].into_iter().filter({ let on = self.settings.clips; move |_| on }) {
            let on = self.settings.clips_space == space;
            let (a, b) = look::pill(ui, &card, pos2(x, s.top()), false, 38.0, Kind::Plain, on.then_some(icon::CHECK), name);
            if a.clicked() {
                self.settings.clips_space = space;
                self.keep();
            }
            x = b.right() + 8.0;
        }
        y = self.small_head(ui, r, q.bottom() + 24.0, "What is new");
        if std::mem::take(&mut self.to_notes) {
            ui.scroll_to_rect(Rect::from_min_size(pos2(r.left(), y - 34.0), vec2(r.width(), 1.0)), Some(egui::Align::Min));
        }
        y = self.all_notes(ui, r, y) + 16.0;
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width() * 0.5 - 4.0, 58.0));
        if self.small_tile(ui, q, icon::SCRIPT, "Railshot on GitHub") {
            pc::show("https://github.com/camwooloo/Railshot");
        }
        if self.small_tile(ui, q.translate(vec2(q.width() + 8.0, 0.0)), icon::DOWNLOAD, "All downloads") {
            pc::show(update::PAGE);
        }
        q.bottom()
    }

    /// The notes of every version, folded up except for those that are open. Gives back where they end.
    fn all_notes(&mut self, ui: &Ui, r: Rect, mut y: f32) -> f32 {
        let (p, c) = (ui.painter().clone(), self.colours);
        for n in notes::all() {
            let open = self.unfolded.contains(n.version);
            let t = ui.ctx().animate_bool_with_time_and_easing(ui.scope_id().with(("notes", n.version)), open, 0.2, egui::emath::easing::cubic_out);
            let width = r.width() - 36.0;
            let inside = if t > 0.0 { (n.height(&p, &c, width) + 22.0) * t } else { 0.0 };
            let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 54.0 + inside));
            let top = Rect::from_min_size(q.min, vec2(q.width(), 54.0));
            let a = look::tap(ui, &format!("{} the notes of {}", if open { "Fold up" } else { "Unfold" }, n.version), top);
            p.rect_filled(q, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &a) * 0.6));
            let name = look::text(&p, pos2(q.left() + 18.0, top.center().y), Align2::LEFT_CENTER, n.version, 17.0, 500.0, c.ink);
            let x = name.right() + 14.0;
            if n.version == pc::VERSION {
                look::text(&p, pos2(x, top.center().y), Align2::LEFT_CENTER, "You have this one", 14.0, 400.0, c.muted);
            } else if t < 1.0 {
                look::short(&p, pos2(x, top.center().y), &n.short(), 14.0, 400.0, c.muted.gamma_multiply(1.0 - t), q.right() - 52.0 - x);
            }
            look::icon(&p, if open { icon::DOWN } else { icon::RIGHT }, pos2(q.right() - 28.0, top.center().y), 16.0, 2.0, c.muted);
            if t > 0.0 {
                n.paint(&p.with_clip_rect(q.intersect(p.clip_rect())), &c, pos2(q.left() + 18.0, top.bottom()), width);
            }
            look::focus(&p, &a, top, 18.0);
            if a.clicked() && !self.unfolded.remove(n.version) {
                self.unfolded.insert(n.version);
            }
            y = q.bottom() + 8.0;
        }
        y
    }

    /// Once after an update: what is new since the version before.
    fn whats_new(&mut self, ui: &mut Ui) {
        let Some(old) = self.updated.clone() else { return };
        if self.settings.seen.as_deref() != Some(pc::VERSION) {
            self.settings.seen = Some(pc::VERSION.into());
            self.keep();
        }
        let c = self.colours;
        let all = ui.max_rect();
        let new = notes::since(&old);
        let mut close = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        egui::Area::new(Id::unique("whats new")).order(egui::Order::Foreground).fixed_pos(pos2(all.left(), all.top() + 72.0)).constrain(false).show(ui.ctx(), |ui| {
            // Nothing behind it can be pressed meanwhile, except for what moves and closes the window.
            ui.allocate_rect(Rect::from_min_max(pos2(all.left(), all.top() + 72.0), all.max), Sense::click_and_drag());
            let p = ui.painter().clone();
            p.rect_filled(all, 0.0, Color32::from_black_alpha(if c.dark { 150 } else { 90 }));
            let width = 640.0_f32.min(all.width() - 40.0);
            let inner = width - 72.0;
            let heads = new.len() > 1;
            let over = if heads { 32.0 } else { 0.0 };
            let long = new.iter().map(|n| n.height(&p, &c, inner) + over).sum::<f32>() + 26.0 * (new.len().max(1) - 1) as f32;
            let (top, bottom) = (124.0, 100.0);
            let height = (top + long + bottom).min(all.height() - 152.0);
            let r = Rect::from_center_size(all.center(), vec2(width, height));
            look::shadow(&p, &c, r, 38.0, 30, 90, 0.35);
            p.rect_filled(r, look::round(38.0), c.panel);
            let at = pos2(r.left() + 70.0, r.top() + 66.0);
            look::glow(&p.with_clip_rect(r), at, 76.0, ORANGE, if c.dark { 0.5 } else { 0.42 });
            p.circle_filled(at, 34.0, c.panel);
            look::mark(&p, at, 38.0, c.ink);
            look::text(&p, pos2(r.left() + 124.0, at.y - 13.0), Align2::LEFT_CENTER, &format!("Railshot {} is here", pc::VERSION), 26.0, 600.0, c.ink);
            look::text(&p, pos2(r.left() + 124.0, at.y + 17.0), Align2::LEFT_CENTER, &format!("This is new since {old}."), 15.0, 400.0, c.muted);
            let area = Rect::from_min_max(pos2(r.left() + 36.0, r.top() + top), pos2(r.right() - 20.0, r.bottom() - bottom));
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let (whole, _) = ui.allocate_exact_size(vec2(inner, long), Sense::hover());
                    let p = ui.painter();
                    let mut y = whole.top();
                    for n in new {
                        if heads {
                            look::text(p, pos2(whole.left(), y), Align2::LEFT_TOP, n.version, 18.0, 600.0, c.ink);
                            y += over;
                        }
                        n.paint(p, &c, pos2(whole.left(), y), inner);
                        y += n.height(p, &c, inner) + 26.0;
                    }
                });
            });
            let y = r.bottom() - 74.0;
            let (a, b) = look::pill(ui, &c, pos2(r.left() + 36.0, y), false, 48.0, Kind::Main, Some(icon::CHECK), "Start building");
            close |= a.clicked();
            if look::pill(ui, &c, pos2(b.right() + 10.0, y), false, 48.0, Kind::Plain, None, "All patch notes").0.clicked() {
                close = true;
                self.act(ui, Do::Notes);
            }
        });
        if close {
            self.updated = None;
        }
    }

    /// Everything there is, by name.
    fn index(&self) -> Vec<(&'static str, String, String, Do)> {
        let mut all: Vec<(&'static str, String, String, Do)> = vec![];
        let mut add = |path: &'static str, name: &str, about: &str, what: Do| all.push((path, name.into(), about.into(), what));
        for (i, t) in TOOLS.iter().enumerate() {
            add(t.icon, t.title, t.about, Desk::ALL.get(i).map_or(Do::Watch, |d| Do::Desk(*d)));
        }
        add(icon::PLUS, "Empty scene", "A player and an open meadow", game("blank", false));
        add(icon::GAMES, "Starter games", "Small games that already play", Do::Go(Page::Games));
        add(icon::FOLDER, "Open a scene", "Yours, and the ones that come with Railshot", Do::Go(Page::Scenes));
        add(icon::PLAY, "Play", "Try the open scene", Do::Want(Want::Play));
        add(icon::DOWNLOAD, "Export your game", "A program with your name and icon, for friends or for Steam", Do::Want(Want::Export));
        add(icon::IMPORT, "Import a model", "GLB, FBX, OBJ, STL or a 3D Builds export", Do::Import);
        add(icon::PEOPLE, "New character", "Choose the face, hair and clothes yourself", Do::Want(Want::NewCharacter));
        add(icon::CUBE, "Roblox place", "Bring one in, make one of the open scene, or send it to Roblox", Do::Desk(Desk::Roblox));
        add(icon::IMPORT, "Unreal Engine project", "Bring your own game over, or make its usmap", Do::Desk(Desk::Unreal));
        add(icon::MUSIC, "Music and sound studio", "Instruments, notes and a mixer", Do::Desk(Desk::Music));
        add(icon::SCENE, "Editor", "Build and change scenes by hand", Do::Desk(Desk::Scene));
        add(icon::EYE, "Watch AI work", "Live pictures of everything it tries", Do::Watch);
        add(icon::PLUG, "Connect to Claude", "So that it can build in Railshot", Do::Connect);
        add(icon::STAR, "What is new", "The patch notes of this version and all before it", Do::Notes);
        add(icon::GEAR, "Settings", "Dark and light colours, project folder, updates, and AI with Blender", Do::Go(Page::Settings));
        for (i, j) in JOBS.iter().enumerate() {
            add(j.icon, j.name, &format!("Ask your AI. {}", j.about), Do::Job(i));
        }
        for g in &GAMES {
            add(icon::GAMES, g.name, &format!("Play this starter game. {}", g.about), game(g.id, true));
        }
        for s in &self.scenes {
            add(icon::SCENE, &pc::title(s), "Open this scene", scene(s, false));
        }
        for (i, t) in THEMES.iter().enumerate() {
            add(icon::SPARK, t.name, "What to ask for with this theme", Do::Theme(i));
        }
        for (id, name) in LOOKS {
            add(icon::LOOK, name, "A look to ask your AI for", Do::Look(id, name));
        }
        for t in &TOOLS {
            for a in t.asks {
                add(icon::SPARK, a, "A sentence for your AI", Do::Sentence(a.into()));
            }
        }
        all
    }

    fn found(&self) -> Vec<(&'static str, String, String, Do)> {
        let words: Vec<String> = self.find.to_lowercase().split_whitespace().map(Into::into).collect();
        let mut all: Vec<_> = self
            .index()
            .into_iter()
            .filter_map(|e| {
                let (name, about) = (e.1.to_lowercase(), e.2.to_lowercase());
                let place = |w: &String| if name.starts_with(w) { Some(0) } else if name.contains(&format!(" {w}")) { Some(1) } else if name.contains(w) { Some(2) } else if about.contains(w) { Some(4) } else { None };
                let score: Option<Vec<i32>> = words.iter().map(place).collect();
                // Things to press come before sentences that happen to have the same word.
                let last = if matches!(e.3, Do::Sentence(_)) { 20 } else { 0 };
                Some((score?.iter().sum::<i32>() + last, e))
            })
            .collect();
        all.sort_by_key(|e| e.0);
        let mut all: Vec<_> = all.into_iter().map(|e| e.1).take(9).collect();
        let own = self.find.trim();
        let own = upper(own);
        all.push((icon::SPARK, format!("\u{201c}{own}\u{201d}"), "Ask your AI for this in your own words".into(), Do::Sentence(own)));
        all
    }

    fn results(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let all = self.found();
        let (down, up, enter) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter)));
        self.chosen = (self.chosen + down as usize).saturating_sub(up as usize).min(all.len() - 1);
        if down || up {
            ui.ctx().memory_mut(|m| m.request_focus(Id::unique("find")));
        }
        let height = ((r.height() - 14.0) / all.len() as f32).min(72.0);
        for (i, (path, name, about, what)) in all.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), r.top() + 14.0 + i as f32 * height), vec2(r.width(), height - 4.0));
            if self.row(ui, q, path, &name, &about, i == self.chosen) || (enter && i == self.chosen) {
                *wish = Some(what);
            }
        }
    }
}

// The right side.
impl Home {
    fn make(&mut self, ui: &mut Ui, r: Rect, time: f64, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let dials = r.bottom() - 280.0;
        let q = Rect::from_min_max(pos2(r.left(), r.top() + 100.0), pos2(r.right(), dials - 148.0));

        // The picture, which fades into the next one.
        let want = self.shows.unwrap_or(THEMES[self.dials[1]].id);
        if self.pictures[1].0 != want {
            self.pictures = [self.pictures[1], (want, time)];
        }
        look::shadow(&p, &c, q, 38.0, 24, 60, 0.18);
        p.rect_filled(q, look::round(38.0), c.tile);
        let come = (((time - self.pictures[1].1) / 0.35) as f32).clamp(0.0, 1.0);
        let under = if come < 1.0 { Some((self.pictures[0].0, 1.0)) } else { None };
        for (id, seen) in under.into_iter().chain([(self.pictures[1].0, come)]) {
            if let Some(t) = look::theme_picture(ui.ctx(), id) {
                look::picture(&p, t, q, 38.0, Color32::WHITE.gamma_multiply(seen));
            }
        }
        if come < 1.0 {
            ui.ctx().request_repaint();
        }

        // The sentence on it.
        let mut words = self.sentence();
        let wide = (r.width() - 72.0).min(820.0);
        let (inner, foot) = (wide - 52.0, dials - 24.0);
        let ink = c.ink;
        let size = if words.len() > 190 { 18.0 } else { 20.0 };
        let mut lay = move |ui: &Ui, t: &dyn egui::TextBuffer, wrap: f32| ui.painter().layout_job(look::job(t.as_str(), size, 500.0, ink, wrap));
        let tall = lay(ui, &words, inner).size().y.clamp(84.0, 150.0);
        let card = Rect::from_min_max(pos2(r.center().x - wide * 0.5, foot - tall - 116.0), pos2(r.center().x + wide * 0.5, foot));
        look::shadow(&p, &c, card, 32.0, 20, 60, 0.16);
        p.rect_filled(card, look::round(32.0), c.panel);
        let field = Rect::from_min_size(card.min + vec2(26.0, 24.0), vec2(inner, tall + 4.0));
        let edited = ui
            .scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                egui::ScrollArea::vertical().id_salt("sentence").auto_shrink(false).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut words).id(Id::unique("sentence")).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(inner).desired_rows(3).layouter(&mut lay);
                    let a = ui.add(edit);
                    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "What to ask"));
                    a.changed()
                })
            })
            .inner
            .inner;
        if edited {
            self.own = Some(words.clone());
        }
        let y = card.bottom() - 76.0;
        let copied = time - self.copied < 3.0;
        let (a, b) = look::pill(ui, &c, pos2(card.left() + 26.0, y), false, 52.0, Kind::Main, Some(if copied { icon::CHECK } else { icon::COPY }), if copied { "Copied, paste it" } else { "Copy for your AI" });
        if a.clicked() {
            ui.ctx().copy_text(words);
            self.copied = time;
            ui.ctx().request_repaint_after(Duration::from_secs_f64(3.05));
        }
        let (a, b) = look::pill(ui, &c, pos2(b.right() + 10.0, y), false, 52.0, Kind::Plain, Some(icon::PLAY), "Watch AI work");
        if a.clicked() {
            *wish = Some(Do::Watch);
        }
        if self.own.is_some() && look::round_button(ui, &c, "Back to the dials' words", pos2(b.right() + 38.0, y + 26.0), 46.0, icon::CLOSE, Some(c.fill)).on_hover_text("Back to the words of the dials").clicked() {
            (self.own, self.shows) = (None, None);
        }

        // The dials.
        let room = r.width().min(900.0);
        for i in 0..3 {
            let x = r.center().x + (i as f32 - 1.0) * (room - 214.0) * 0.5;
            self.dial(ui, i, pos2(x, dials + 90.0));
        }
    }

    fn turn(&mut self, i: usize, by: isize) {
        let n = [JOBS.len(), THEMES.len(), FEELINGS.len()][i] as isize;
        self.dials[i] = (self.dials[i] as isize + by).rem_euclid(n) as usize;
        self.turned[i] += by as f32;
        (self.own, self.shows) = (None, None);
    }

    fn dial(&mut self, ui: &mut Ui, i: usize, at: Pos2) {
        let (p, c) = (ui.painter().clone(), self.colours);
        let now = self.dials[i];
        let (label, value, path, count) = match i {
            0 => ("Make", JOBS[now].name, Some(JOBS[now].icon), JOBS.len()),
            1 => ("Theme", THEMES[now].name, None, THEMES.len()),
            _ => ("Feeling", FEELINGS[now].0, Some(FEELINGS[now].1), FEELINGS.len()),
        };
        // Whatever else has moved the dial, the pointer takes the short way there.
        let off = (now as f32 - self.turned[i]).rem_euclid(count as f32);
        self.turned[i] += if off > count as f32 * 0.5 { off - count as f32 } else { off };
        let r = Rect::from_center_size(at, Vec2::splat(180.0));
        look::shadow(&p, &c, r, 90.0, 12, 34, 0.16);
        p.circle_filled(at, 90.0, c.panel);
        let a = ui.interact(r, ui.scope_id().with(("dial", i)), Sense::click_and_drag());
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{label}: {value}")));
        if a.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            // The wheel turns it too.
            let wheel: f32 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
            if wheel != 0.0 {
                self.turn(i, -wheel.signum() as isize);
            }
        }
        // A press on a dot goes there, one in the middle goes on, and it can be turned with the mouse held down.
        let angle = |m: Pos2| ((m - at).angle() / std::f32::consts::TAU + 0.25).rem_euclid(1.0) * count as f32;
        if let Some(m) = a.interact_pointer_pos()
            && (a.dragged() || a.clicked())
        {
            let far = (m - at).length();
            if far > 62.0 || (a.dragged() && far > 18.0) {
                let to = angle(m).round() as usize % count;
                let by = (to as isize - now as isize).rem_euclid(count as isize);
                let by = if by > count as isize / 2 { by - count as isize } else { by };
                if by != 0 {
                    self.turn(i, by);
                }
            } else if a.clicked() {
                self.turn(i, 1);
            }
        }
        if a.has_focus() {
            let (on, back) = ui.input(|i| (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown)));
            if on != back {
                self.turn(i, if on { 1 } else { -1 });
            }
            look::focus(&p, &a, r, 90.0);
        }
        for d in 0..count {
            let dir = Vec2::angled((d as f32 / count as f32 - 0.25) * std::f32::consts::TAU);
            p.circle_filled(at + dir * 78.0, 3.5, if d == self.dials[i] { ORANGE } else { c.dots });
        }
        p.circle_filled(at, 64.0, c.tile);
        match path {
            Some(d) => look::icon(&p, d, at, 48.0, 1.5, HOT),
            None => {
                if let Some(t) = look::theme_picture(ui.ctx(), THEMES[self.dials[1]].id) {
                    look::picture(&p, t, Rect::from_center_size(at, Vec2::splat(128.0)), 64.0, Color32::WHITE);
                }
            }
        }
        let turn = spring(ui.ctx(), ui.scope_id().with(("turn", i)), self.turned[i]) / count as f32;
        let dir = Vec2::angled((turn - 0.25) * std::f32::consts::TAU);
        for (width, color) in [(12.0, c.tile), (8.0, ORANGE)] {
            let ends = [at + dir * 56.0, at + dir * 39.0];
            p.line_segment(ends, Stroke::new(width, color));
            for e in ends {
                p.circle_filled(e, width * 0.5, color);
            }
        }

        let y = at.y + 122.0;
        for (name, path, side, by) in [("Back", icon::LEFT, -87.0, -1), ("Next", icon::RIGHT, 87.0, 1)] {
            if look::round_button(ui, &c, &format!("{label}: {name}"), pos2(at.x + side, y), 40.0, path, Some(c.panel)).clicked() {
                self.turn(i, by);
            }
        }
        look::text(&p, pos2(at.x, y - 11.0), Align2::CENTER_CENTER, label, 14.0, 400.0, c.muted);
        look::text(&p, pos2(at.x, y + 9.0), Align2::CENTER_CENTER, value, 18.0, 500.0, c.ink);
    }

    fn watch(&mut self, ui: &mut Ui, r: Rect, time: f64, wish: &mut Option<Do>) {
        let c = self.colours;
        let tests = self.watcher.as_ref().map(Watcher::now).unwrap_or_default();
        let q = Rect::from_min_max(pos2(r.left(), r.top() + 100.0), pos2(r.right(), r.bottom() - 238.0));
        let below = Rect::from_min_max(pos2(r.left(), q.bottom() + 18.0), pos2(r.right(), r.bottom() - 34.0));
        let p = ui.painter().clone();
        look::shadow(&p, &c, q, 38.0, 24, 60, 0.18);
        p.rect_filled(q, look::round(38.0), c.tile);
        let Some(t) = tests.iter().find(|t| Some(t.entry.pid) == self.watched).or(tests.first()) else {
            return self.nobody(ui, q, below, wish);
        };
        self.watched = Some(t.entry.pid);
        if let Some(i) = &t.picture {
            look::picture(&p, (i.id(), i.resolution_vec2()), q, 38.0, Color32::WHITE);
        } else {
            let words = t.entry.waiting.clone().or(t.trouble.clone()).unwrap_or_else(|| "Waiting for the first picture...".into());
            look::text(&p, q.center(), Align2::CENTER_CENTER, &words, 18.0, 400.0, Color32::from_gray(0xb8));
        }

        // What it does now, on both sides of a black circle.
        let bar = Rect::from_center_size(pos2(q.center().x, q.top() + 78.0), vec2((q.width() - 60.0).min(840.0), 88.0));
        look::shadow(&p, &c, bar, 44.0, 20, 60, 0.22);
        p.rect_filled(bar, look::round(44.0), c.panel);
        let at = bar.center();
        p.circle_filled(at, 73.0, c.panel);
        look::glow(&p, at, 104.0, ORANGE, 0.3);
        p.circle_filled(at, 66.0, c.tile);
        p.circle_stroke(at, 60.0, Stroke::new(6.0, Color32::from_rgb(0x38, 0x38, 0x3c)));
        look::arc(&p, at, 60.0, (time * 0.35).fract() as f32, 0.28, Stroke::new(6.0, ORANGE));
        look::icon(&p, icon::EYE, at - vec2(0.0, 11.0), 32.0, 1.7, HOT);
        let count = if tests.len() == 1 { "Live".into() } else { format!("{} live", tests.len()) };
        look::text(&p, at + vec2(0.0, 20.0), Align2::CENTER_CENTER, &count, 16.0, 600.0, Color32::WHITE);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let room = bar.width() * 0.5 - 73.0 - 44.0;
        let side = |x: f32, small: &str, words: &str| {
            look::text(&p, pos2(x, at.y - 13.0), Align2::LEFT_CENTER, small, 14.0, 400.0, c.muted);
            look::short(&p, pos2(x, at.y + 11.0), words, 19.0, 500.0, c.ink, room);
        };
        let doing = if t.doing.is_empty() { "Getting ready".into() } else { upper(&t.doing) };
        side(bar.left() + 32.0, if t.entry.by.is_empty() { "AI, now" } else { &t.entry.by }, &doing);
        let what = [&t.entry.about, &t.scene, &t.entry.name].into_iter().find(|w| !w.is_empty()).cloned().unwrap_or_default();
        side(at.x + 73.0 + 18.0, "Trying out", &upper(&what));

        // The others, to look at instead.
        if tests.len() > 1 {
            for (i, o) in tests.iter().take(6).enumerate() {
                let s = Rect::from_min_size(pos2(q.left() + 22.0 + i as f32 * 126.0, q.bottom() - 90.0), vec2(116.0, 68.0));
                let a = look::tap(ui, &format!("Watch {} {}", o.entry.name, o.entry.pid), s);
                p.rect_filled(s.expand(3.0), look::round(17.0), if o.entry.pid == t.entry.pid { ORANGE } else { c.panel });
                p.rect_filled(s, look::round(14.0), c.tile);
                match &o.picture {
                    Some(i) => look::picture(&p, (i.id(), i.resolution_vec2()), s, 14.0, Color32::WHITE),
                    None => drop(look::short(&p, pos2(s.left() + 10.0, s.center().y), &o.entry.name, 13.0, 400.0, Color32::WHITE, 96.0)),
                }
                look::focus(&p, &a, s, 14.0);
                if a.clicked() {
                    self.watched = Some(o.entry.pid);
                }
            }
        }

        let mut x = q.right() - 22.0;
        for (kind, path, words) in [(Kind::Plain, icon::CLOSE, "Stop"), (Kind::Hot, icon::EYE, "Open its window")] {
            let float = Palette { fill: c.panel, ..c };
            let (a, b) = look::pill(ui, &float, pos2(x, q.bottom() - 74.0), true, 52.0, kind, Some(path), words);
            x = b.left() - 10.0;
            if a.clicked() {
                if words == "Stop" { watch::stop(&t.entry) } else { watch::tell(&t.entry, "show") }
            }
        }
        self.steps(ui, below, t);
    }

    /// The last things it has done, the newest first.
    fn steps(&self, ui: &Ui, r: Rect, t: &Test) {
        let (p, c) = (ui.painter(), self.colours);
        look::panel(p, &c, r, 34.0);
        let inside = r.shrink(14.0);
        let shown = 5;
        let width = (inside.width() - 6.0 * (shown - 1) as f32) / shown as f32;
        if t.recent.is_empty() {
            look::text(p, r.center(), Align2::CENTER_CENTER, "What it does appears here, step by step.", 17.0, 400.0, c.muted);
        }
        for (i, (ago, words)) in t.recent.iter().take(shown).enumerate() {
            let q = Rect::from_min_size(pos2(inside.left() + i as f32 * (width + 6.0), inside.top()), vec2(width, inside.height()));
            let now = i == 0;
            if now {
                p.rect_filled(q, look::round(26.0), if c.dark { c.fill } else { c.tile });
            }
            let tile = Rect::from_min_size(q.min + Vec2::splat(16.0), Vec2::splat(42.0));
            p.rect_filled(tile, look::round(13.0), if now { ORANGE } else { c.fill });
            look::icon(p, for_words(words), tile.center(), 20.0, 2.0, if now { look::EMBER } else { c.ink });
            let ink = if now && !c.dark { Color32::WHITE } else { c.ink };
            let b = look::lines(p, pos2(q.left() + 16.0, tile.bottom() + 11.0), Align2::LEFT_TOP, words, 16.0, 500.0, ink, width - 28.0).bottom();
            let when = match ago {
                0..=2 => "just now".into(),
                3..=99 => format!("{ago} seconds ago"),
                _ => format!("{} minutes ago", ago / 60),
            };
            look::text(p, pos2(q.left() + 16.0, b + 3.0), Align2::LEFT_TOP, &when, 14.0, 400.0, if now { Color32::from_gray(0xb8) } else { c.muted });
        }
    }

    /// Nothing is running, so this page says how to change that.
    fn nobody(&mut self, ui: &mut Ui, q: Rect, below: Rect, wish: &mut Option<Do>) {
        let (p, c) = (ui.painter().clone(), self.colours);
        if let Some(t) = look::theme_picture(ui.ctx(), THEMES[self.dials[1]].id) {
            look::picture(&p, t, q, 38.0, Color32::from_gray(0x58));
        }
        let y = q.center().y;
        look::text(&p, pos2(q.center().x, y - 46.0), Align2::CENTER_CENTER, "You see your AI's work here, live", 34.0, 600.0, Color32::WHITE);
        look::lines(&p, pos2(q.center().x, y - 12.0), Align2::CENTER_TOP, "As soon as it builds or tests something, its pictures and steps appear. It never takes over your screen.", 17.0, 400.0, Color32::from_gray(0xe2), 560.0);
        look::panel(&p, &c, below, 34.0);
        let on = self.claude.on();
        let steps = [
            (icon::PLUG, if on { "Claude is connected" } else { "Connect Claude" }, if on { "Done. It knows how to use Railshot." } else { "One press, up at the right." }, on),
            (icon::COPY, "Copy a sentence", "Turn the dials until it says what you want.", false),
            (icon::SPARK, "Paste it to your AI", "In a new chat. Then watch this page.", false),
        ];
        let width = (below.width() - 28.0) / 3.0;
        for (i, (path, name, about, done)) in steps.into_iter().enumerate() {
            let s = Rect::from_min_size(below.min + vec2(14.0 + i as f32 * width, 14.0), vec2(width - 6.0, below.height() - 28.0));
            let a = look::tap(ui, name, s);
            p.rect_filled(s, look::round(26.0), c.fill.gamma_multiply(look::lit(ui, &a)));
            let tile = Rect::from_min_size(s.min + Vec2::splat(18.0), Vec2::splat(46.0));
            look::tile(&p, &c, tile, if done { icon::CHECK } else { path }, HOT);
            look::text(&p, pos2(tile.left(), tile.bottom() + 14.0), Align2::LEFT_TOP, name, 18.0, 500.0, c.ink);
            look::lines(&p, pos2(tile.left(), tile.bottom() + 40.0), Align2::LEFT_TOP, about, 14.0, 400.0, c.muted, width - 40.0);
            look::focus(&p, &a, s, 26.0);
            if a.clicked() {
                match i {
                    0 if !on => *wish = Some(Do::Connect),
                    0 => self.claude_card = true,
                    _ => *wish = Some(Do::Go(Page::Ask)),
                }
            }
        }
    }
}

pub(crate) fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A fitting icon for what the engine says that an AI tool has done.
pub(crate) fn for_words(words: &str) -> &'static str {
    let w = words.to_lowercase();
    let any = |all: &[&str]| all.iter().any(|a| w.contains(a));
    if any(&["picture"]) {
        icon::EYE
    } else if any(&["walk", "play"]) {
        icon::PLAY
    } else if any(&["speed", "measure"]) {
        icon::SPEED
    } else if any(&["sound", "music", "listen"]) {
        icon::MUSIC
    } else if any(&["script", "code"]) {
        icon::SCRIPT
    } else if any(&["character", "figure"]) {
        icon::PEOPLE
    } else if any(&["style", "look"]) {
        icon::LOOK
    } else if any(&["import"]) {
        icon::IMPORT
    } else if any(&["saved", "opened"]) {
        icon::FOLDER
    } else {
        icon::SCENE
    }
}

/// Goes to a value like a spring: a little too far, and back.
fn spring(ctx: &egui::Context, id: Id, to: f32) -> f32 {
    const LONG: f64 = 0.45;
    let time = ctx.input(|i| i.time);
    let (mut from, mut goal, mut since): (f32, f32, f64) = ctx.data(|d| d.get_temp(id)).unwrap_or((to, to, time - LONG));
    let at = |from: f32, goal: f32, since: f64| {
        let t = ((time - since) / LONG).clamp(0.0, 1.0) as f32 - 1.0;
        from + (goal - from) * (1.0 + 2.3 * t * t * t + 1.3 * t * t)
    };
    if goal != to {
        (from, goal, since) = (at(from, goal, since), to, time);
    }
    ctx.data_mut(|d| d.insert_temp(id, (from, goal, since)));
    if time - since < LONG {
        ctx.request_repaint();
    }
    at(from, goal, since)
}

/// A switch with its words at the right. True when it was pressed.
fn switch(ui: &mut Ui, c: &Palette, r: Rect, name: &str, words: &str, on: bool) -> bool {
    let p = ui.painter().clone();
    let a = look::tap(ui, name, r);
    let way = toggle(ui, c, pos2(r.left() + 22.0, r.center().y), name, on);
    look::text(&p, pos2(way.right() + 10.0, r.center().y), Align2::LEFT_CENTER, words, 15.0, 400.0, c.ink);
    look::focus(&p, &a, r, 12.0);
    a.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(find: &str) -> Home {
        Home { find: find.into(), scenes: vec!["old-town".into()], ..Home::demo("", false, PathBuf::new()) }
    }

    #[test]
    fn everything_can_be_found() {
        for (words, first) in [
            ("music", "Music and sound studio"),
            ("dark colours", "Settings"),
            ("blender", "Settings"),
            ("old t", "Old town"),
            ("neon", "Neon city"),
            ("import", "Import a model"),
            ("claude", "Connect to Claude"),
            ("watch", "Watch AI work"),
            ("hair", "Make someone"),
            ("patch notes", "What is new"),
        ] {
            assert_eq!(home(words).found()[0].1, first, "{words}");
        }
        // Anything else becomes a sentence, whatever the first letter is.
        assert_eq!(home("a flying whale").found()[0].3, Do::Sentence("A flying whale".into()));
        assert_eq!(home("élan").found()[0].1, "\u{201c}Élan\u{201d}");
    }

    #[test]
    fn whats_new_shows_once_and_goes_away() {
        let ctx = egui::Context::default();
        look::dress(&ctx);
        let mut h = Home::demo("updated=0.2.0", false, PathBuf::new());
        let frame = |h: &mut Home, keys: &[Key]| {
            let events = keys.iter().map(|k| egui::Event::Key { key: *k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }).collect();
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, ..Default::default() };
            // egui complains in debug builds when nobody takes its pictures.
            ctx.run_ui(input, |ui| h.show(ui, &mut Asks::default(), &mut |_, _, _, _| {})).textures_delta.clear();
        };
        frame(&mut h, &[]);
        assert!(h.updated.is_some());
        // From now on the next start won't show it, however this one ends.
        assert_eq!(h.settings.seen.as_deref(), Some(pc::VERSION));
        h.page = Page::Settings;
        frame(&mut h, &[Key::Escape]);
        assert!(h.updated.is_none() && h.page == Page::Settings, "Escape closes only what is in front");
    }

    #[test]
    fn dials_turn_both_ways_and_change_the_sentence() {
        let mut h = home("");
        h.turn(1, -1);
        assert_eq!((h.dials[1], h.turned[1]), (15, -1.0));
        assert!(h.sentence().contains("meadow"));
        h.own = Some("Mine".into());
        assert_eq!(h.sentence(), "Mine");
        h.turn(0, 1);
        assert!(h.sentence().starts_with("Make a hero who fits my cartoon level"));
    }
}

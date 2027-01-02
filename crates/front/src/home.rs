//! The frame of the program: the homepage, the page with the dials, and the bar with all tools, which lies below the
//! homepage and folds up into the left side everywhere else. The engine puts its editors into the frame, so everything
//! stays in one window.
//!
//! `frame.rs` has the bar, the top and how everything moves between the two layouts, `start.rs` the homepage, `make.rs`
//! the dials, and `pops.rs` the small windows that lie over a page.

mod frame;
mod make;
mod pops;
mod reel;
mod start;

use crate::look::{self, HOT, Kind, ORANGE, Palette, icon};
use crate::pc::{self, Light, Settings};
use crate::themes::{self, GAMES, JOBS, LOOKS, THEMES, TOOLS};
use crate::watch::{self, Test, Watcher};
use crate::window::{Asks, View};
use crate::{claude, notes, project, update};
use egui::{Align2, Color32, Id, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const SIZE: Vec2 = vec2(1440.0, 900.0);
const RAIL: f32 = 136.0;

/// How large everything is painted in a window of this size.
pub fn zoom(window: Vec2) -> f32 {
    crate::window::zoom(&crate::window::Shape { title: "", size: SIZE, flexible: true }, window)
}

/// Every page with an editor. `GROUPS` says how they stand together in the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Desk {
    Scene,
    Map,
    Land,
    Characters,
    Motions,
    Looks,
    Graphics,
    Blocks,
    /// NVIDIA's SimReady assets.
    Assets,
    Effects,
    Weapons,
    Menus,
    Cutscenes,
    Music,
    Controls,
    /// The scripts of a game, also those for Roblox.
    Scripts,
    Unreal,
}

impl Desk {
    pub const ALL: [Self; 17] = [Self::Scene, Self::Map, Self::Land, Self::Characters, Self::Motions, Self::Looks, Self::Graphics, Self::Blocks, Self::Assets, Self::Effects, Self::Weapons, Self::Menus, Self::Cutscenes, Self::Music, Self::Controls, Self::Scripts, Self::Unreal];
    /// It only has buttons and no picture of a scene, so nothing moves by itself.
    pub fn flat(self) -> bool {
        matches!(self, Self::Music | Self::Controls | Self::Scripts | Self::Unreal)
    }
    pub fn name(self) -> &'static str {
        self.tool().name
    }
    /// By the name of the page, or of the group in the bar that it opens with.
    pub fn find(name: &str) -> Option<Self> {
        let is = |n: &str| n.eq_ignore_ascii_case(name);
        let own = Self::ALL.into_iter().find(|d| is(d.name()) || is(&format!("{d:?}")));
        // Games for Roblox had a page of their own once.
        own.or_else(|| is("roblox").then_some(Self::Scripts)).or_else(|| GROUPS.iter().find(|g| is(g.name)).map(|g| g.desks[0].0))
    }
    /// Its place in the bar.
    fn group(self) -> usize {
        GROUPS.iter().position(|g| g.desks.iter().any(|d| d.0 == self)).unwrap_or(0)
    }
    fn tool(self) -> &'static themes::Tool {
        &TOOLS[self as usize]
    }
}

/// What stands in the bar: one thing that people do, with one or more pages for it.
pub struct Group {
    pub name: &'static str,
    pub icon: &'static str,
    /// The pages, and what each is called in the row above it.
    pub desks: &'static [(Desk, &'static str)],
}

pub const GROUPS: [Group; 9] = [
    Group { name: "World", icon: icon::SCENE, desks: &[(Desk::Scene, "Build"), (Desk::Map, "Map"), (Desk::Land, "Land"), (Desk::Looks, "Look"), (Desk::Graphics, "Graphics"), (Desk::Scripts, "Scripts")] },
    Group { name: "Characters", icon: icon::PEOPLE, desks: &[(Desk::Characters, "Characters")] },
    Group { name: "Motions", icon: icon::MOTION, desks: &[(Desk::Motions, "Motions")] },
    Group { name: "Assets", icon: icon::BOX, desks: &[(Desk::Blocks, "Building blocks"), (Desk::Assets, "Real objects"), (Desk::Weapons, "Weapons"), (Desk::Unreal, "From Unreal")] },
    Group { name: "Effects", icon: icon::SPARK, desks: &[(Desk::Effects, "Effects")] },
    Group { name: "UI", icon: icon::MENUS, desks: &[(Desk::Menus, "UI")] },
    Group { name: "Cutscenes", icon: icon::FILM, desks: &[(Desk::Cutscenes, "Cutscenes")] },
    Group { name: "Music", icon: icon::MUSIC, desks: &[(Desk::Music, "Music")] },
    Group { name: "Controls", icon: icon::KEYS, desks: &[(Desk::Controls, "Controls")] },
];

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
    /// Make a program of the project, or a place for Roblox.
    Export { roblox: bool },
    /// Choose a recording of a movement.
    BringMotion,
    /// Choose a place from Roblox.
    BringRoblox,
}

/// Everything that can be pressed and does more than change this window.
#[derive(Clone, Debug, PartialEq)]
enum Do {
    Home,
    /// The page with the dials.
    Make,
    Pop(Pop),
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
    /// One that is known already.
    Project(PathBuf),
    /// Choose the folder of a project.
    Folder,
    /// Choose the file of a project.
    File,
    /// The list of the homepage with this number.
    Shelf(usize),
    /// A kind of game with a theme.
    Idea(usize, usize),
    WatchOne(u32),
    /// Open the video of one, or throw it away.
    Clip(PathBuf),
    DeleteClip(PathBuf),
    Update,
}

/// Small windows over a page. There is one at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pop {
    Settings,
    Search,
    Export,
    Import,
    Projects,
    /// What AI tools are doing right now.
    Work,
    /// What AI tools have changed.
    Clips,
    /// Everything that a dial can point at.
    Pick(usize),
}

enum News {
    Claude(claude::State, Option<Result<(), String>>),
    Scenes(Vec<(String, u64)>, Vec<project::Recent>),
    Clips(Vec<crate::clips::Clip>),
    Update(Result<Option<String>, String>),
    Chosen(Option<PathBuf>),
    /// A folder, or the file of a project.
    Project(Option<PathBuf>),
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

/// A file that another thread writes. The program doesn't end before that is done.
struct Writing(Option<std::thread::JoinHandle<()>>);

impl Drop for Writing {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}

pub struct Home {
    settings: Settings,
    /// AI tools may run scripts in Blender.
    scripts: bool,
    colours: Palette,
    project: PathBuf,
    /// By name, with the time each was saved last, the newest first.
    scenes: Vec<(String, u64)>,
    /// Projects that were open here, the last one first.
    recent: Vec<project::Recent>,
    /// What to make, a number in `JOBS`.
    job: usize,
    /// What the other dials point at, by their names, so that a theme stays while the job changes.
    points: BTreeMap<&'static str, usize>,
    /// Where the pointers of the dials are, in steps. They turn on and never jump back.
    turned: BTreeMap<&'static str, f32>,
    /// The dial that was turned last, and when.
    changed: (usize, f64),
    /// The person's own words, once they have changed the sentence.
    own: Option<String>,
    copied: f64,
    /// The page with the dials is open.
    making: bool,
    pop: Option<Pop>,
    /// The one that a press beside it has just closed. Its own button must not open it again with the same press.
    shut: Option<Pop>,
    pop_since: f64,
    /// The list on the homepage, and how far it is moved.
    shelf: usize,
    slid: f32,
    /// The page that was open last in each group of the bar.
    last: [Option<Desk>; GROUPS.len()],
    moves: frame::Moves,
    /// Where light or dark stands on the homepage, left of everything else at the top.
    moon: Option<f32>,
    /// The buttons that small windows hang on.
    under: HashMap<&'static str, Rect>,
    /// A thread looks for projects that are opened from outside.
    listens: bool,
    /// What AI tools have changed, the newest first.
    clips: Vec<crate::clips::Clip>,
    reel: reel::Reel,
    /// When somebody looked for more of them.
    looked_for_clips: f64,
    /// The file with the picture of a scene that was written last.
    writing: Writing,
    /// Pictures of scenes as they were left, once they have been looked for.
    faces: HashMap<(PathBuf, String), Option<egui::TextureHandle>>,
    find: String,
    chosen: usize,
    /// A picture other than that of the theme.
    shows: Option<&'static str>,
    pictures: [(frame::Shown, f64); 2],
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
    /// The file name of the scene that is open, if there is an engine that can play it.
    pub scene: Option<String>,
    /// It is a game for Roblox.
    pub roblox: bool,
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
    pub fn new(project: PathBuf) -> Result<Self, String> {
        let mut settings = Settings::load();
        settings.project = Some(project.clone());
        pc::project(&mut settings)?;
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
            recent: vec![],
            job: 0,
            points: BTreeMap::new(),
            turned: BTreeMap::new(),
            changed: (0, -10.0),
            own: None,
            copied: -10.0,
            making: false,
            pop: None,
            shut: None,
            pop_since: -10.0,
            shelf: 0,
            slid: 0.0,
            last: [None; GROUPS.len()],
            moves: Default::default(),
            moon: None,
            under: HashMap::new(),
            faces: HashMap::new(),
            writing: Writing(None),
            listens: false,
            clips: vec![],
            reel: Default::default(),
            looked_for_clips: 0.0,
            find: String::new(),
            chosen: 0,
            shows: None,
            pictures: [(frame::Shown::Nothing, -10.0), (frame::Shown::Nothing, -10.0)],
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
            scene: None,
            roblox: false,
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
        let scenes = scenes_of(&project);
        let now = project::now();
        let recent = [("My game", "ember-ruins", 2), ("Copper street", "gaslight-lanes", 26), ("Long valley", "wild-valley", 100), ("Quiet moon", "moon-base", 200)];
        let recent = recent.map(|(name, scene, hours)| project::Recent { folder: name.into(), scene: scene.into(), time: now - hours * 3600 });
        let mut h = Self { demo: true, scenes, recent: recent.into(), scene: Some("ember-ruins".into()), claude_known: true, claude: State { code: Link::On, desktop: Link::Missing }, ..Self::with(settings, project) };
        for w in scene.split(',') {
            let (word, value) = w.split_once('=').unwrap_or((w, ""));
            let n = value.parse().unwrap_or(0);
            match word {
                "job" => h.set_dial(0, n),
                "theme" => h.set_dial(h.dials().iter().position(|d| d.name == "Theme").map_or(0, |i| i + 1), n),
                "make" => h.making = true,
                "desk" => h.desk = Some(Desk::ALL[n % Desk::ALL.len()]),
                "asking" => h.asking = true,
                "games" => h.shelf = 1,
                "scenes" => {
                    h.shelf = 2;
                    h.scenes = ["ember-ruins", "red-moor", "neon-city", "landing-bay", "summer-road"].iter().enumerate().map(|(i, s)| (s.to_string(), now - 4000 * (1 + i as u64 * i as u64 * 9))).collect();
                }
                "settings" => h.pop = Some(Pop::Settings),
                "export" => h.pop = Some(Pop::Export),
                "clips" => h.clips = Self::some_clips(now),
                "allclips" => h.pop = Some(Pop::Clips),
                "import" => h.pop = Some(Pop::Import),
                "projects" => h.pop = Some(Pop::Projects),
                "work" => h.pop = Some(Pop::Work),
                "pick" => (h.making, h.pop) = (true, Some(Pop::Pick(n))),
                "find" => (h.pop, h.find) = (Some(Pop::Search), value.into()),
                "watch" => h.watching = true,
                "busy" => h.watcher = Some(Watcher::still(vec![
                    Test { entry: watch::Entry { background: true, by: "Claude".into(), about: "the long jump".into(), worked: now * 1000, ..Default::default() }, doing: "walking over the roofs".into(), scene: "Rooftop run".into(), ..Default::default() },
                    Test { entry: watch::Entry { background: true, by: "Claude".into(), about: "ways out of the map".into(), worked: now * 1000, ..Default::default() }, doing: "taking a picture".into(), scene: "Dungeon escape".into(), ..Default::default() },
                ])),
                "off" => h.claude = State { code: Link::Off, desktop: Link::Off },
                "none" => h.claude = State::default(),
                "card" => h.claude_card = true,
                "notes" => (h.pop, h.to_notes) = (Some(Pop::Settings), true),
                "unfold" => h.unfolded = notes::all().iter().map(|n| n.version).collect(),
                "updated" => h.updated = Some(value.into()),
                "update" => h.newer = Newer::Ready("0.3.0".into()),
                _ => {}
            }
        }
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
        if self.demo {
            return;
        }
        self.in_background(ctx, || News::Claude(claude::state(), None));
        let project = self.project.clone();
        self.in_background(ctx, move || News::Scenes(scenes_of(&project), project::recent()));
        self.look_for_clips(ctx);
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
                News::Scenes(s, r) => (self.scenes, self.recent) = (s, r),
                News::Clips(all) => self.take_clips(all),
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
                News::Project(Some(f)) => self.open_project(&f, time),
                News::Chosen(None) | News::Project(None) => {}
            }
        }
    }

    /// `what` is a folder, or the file of a project in it.
    fn open_project(&mut self, what: &Path, time: f64) {
        let ready = project::folder(what).and_then(|f| {
            std::fs::create_dir_all(f.join("scenes")).map_err(|e| e.to_string())?;
            project::give_file(&f)?;
            Ok(f)
        });
        match ready {
            Ok(f) if f == self.project => self.say("This project is open already.", false, time),
            Ok(f) => self.wants.push(Want::Project(f)),
            Err(e) => self.say(&format!("That project can't be opened: {e}"), true, time),
        }
    }

    /// The window goes over to another project now, which also opens the next time. Not before: whoever keeps unsaved
    /// changes stays where they are.
    pub fn gone_to(&mut self, folder: &Path) {
        self.settings.project = Some(folder.into());
        self.keep();
    }

    pub fn say(&mut self, words: &str, bad: bool, time: f64) {
        self.note = Some(Note { words: words.into(), bad, until: time + if bad { 9.0 } else { 5.0 } });
    }

    /// Show an editor, or the homepage.
    pub fn open(&mut self, desk: Option<Desk>) {
        (self.desk, self.watching, self.asking, self.making, self.pop) = (desk, false, false, false, None);
        if let Some(d) = desk {
            self.last[d.group()] = Some(d);
        }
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

    fn act(&mut self, ui: &Ui, what: Do) {
        let time = ui.input(|i| i.time);
        let ctx = ui.ctx().clone();
        match what {
            Do::Home => {
                self.open(None);
                self.faces.clear();
                self.look_around(&ctx);
            }
            Do::Make => {
                self.open(None);
                self.making = true;
            }
            Do::Pop(p) => {
                // A second press on its button closes it again.
                if self.pop.take() != Some(p) && self.shut.take() != Some(p) {
                    (self.pop, self.pop_since, self.claude_card, self.asking) = (Some(p), time, false, false);
                    self.find.clear();
                    match p {
                        Pop::Settings if !self.demo => self.scripts = pc::scripts_allowed(),
                        Pop::Search => ctx.memory_mut(|m| m.request_focus(Id::unique("find"))),
                        Pop::Projects => self.look_around(&ctx),
                        _ => {}
                    }
                }
            }
            Do::Notes => {
                (self.to_notes, self.pop, self.shut) = (true, None, None);
                self.act(ui, Do::Pop(Pop::Settings));
            }
            Do::Watch => {
                self.open(None);
                self.watching = true;
                self.look_around(&ctx);
            }
            Do::Clip(f) => self.open_clip(&f, time),
            Do::DeleteClip(f) => self.delete_clip(&f, time),
            Do::WatchOne(pid) => {
                self.act(ui, Do::Watch);
                self.watched = Some(pid);
            }
            Do::Idea(kind, theme) => {
                self.act(ui, Do::Make);
                self.take_idea(kind, theme);
            }
            Do::Desk(d) => self.open(Some(d)),
            Do::Want(mut w) => {
                if let Want::Game { plain, .. } = &mut w {
                    *plain = self.plain();
                }
                self.open(match w {
                    Want::NewCharacter => Some(Desk::Characters),
                    Want::BringMotion => Some(Desk::Motions),
                    Want::Project(_) => self.desk,
                    // They only open a window over the page.
                    Want::Export { .. } if self.desk.is_some() => self.desk,
                    _ => Some(Desk::Scene),
                });
                self.wants.push(w);
            }
            // A window of Windows would hold up pictures and tests.
            Do::Import | Do::Folder | Do::File if self.demo => self.pop = None,
            Do::Import => {
                self.pop = None;
                self.in_background(&ctx, || News::Chosen(pc::choose_model()));
            }
            Do::Folder => {
                self.pop = None;
                self.in_background(&ctx, || News::Project(pc::choose_folder()));
            }
            Do::File => {
                self.pop = None;
                self.in_background(&ctx, || News::Project(pc::choose_project()));
            }
            Do::Project(f) if f == self.project || self.demo => self.open(Some(Desk::Scene)),
            Do::Project(f) => {
                self.pop = None;
                self.open_project(&f, time);
            }
            Do::Shelf(i) => {
                self.act(ui, Do::Home);
                (self.shelf, self.slid) = (i, 0.0);
            }
            Do::Sentence(s) => {
                self.act(ui, Do::Make);
                self.own = Some(s);
            }
            Do::Look(id, name) => {
                self.act(ui, Do::Make);
                self.shows = Some(id);
                self.own = Some(format!("Give my scene the {} look and keep everything where it is.", name.to_lowercase()));
            }
            Do::Job(i) => {
                self.act(ui, Do::Make);
                self.set_dial(0, i);
            }
            Do::Theme(i) => {
                self.act(ui, Do::Make);
                if !self.dials().iter().any(|d| d.name == "Theme") {
                    self.set_dial(0, 0);
                }
                if let Some(d) = self.dials().iter().position(|d| d.name == "Theme") {
                    self.set_dial(d + 1, i);
                }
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
            Do::Update => {
                if !self.demo && pc::examples().is_none() {
                    self.say("This copy was built from the source, so it doesn't update itself.", false, time);
                }
                self.look_for_update(&ctx, true);
            }
        }
    }
}

/// The scenes of a project with the time each was saved, the newest first.
fn scenes_of(folder: &Path) -> Vec<(String, u64)> {
    let mut all: Vec<_> = pc::scenes(folder).into_iter().map(|s| (project::saved(folder, &s), s)).map(|(t, s)| (s, t)).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.1));
    all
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
    /// Paint the whole window. `editor` gets the place for the open editor, and above it for its own buttons.
    pub fn show(&mut self, ui: &mut Ui, asks: &mut Asks, editor: &mut dyn FnMut(&mut Ui, Desk, Rect, Rect)) {
        let time = ui.input(|i| i.time);
        let ctx = ui.ctx().clone();
        let first = !self.begun;
        if first {
            self.begun = true;
            self.begin(&ctx);
        }
        if self.looked.is_some_and(|l| l.elapsed() > update::EVERY) {
            self.look_for_update(&ctx, false);
        }
        self.hear(time);
        self.keep_track(ui, time);
        let dark = match self.settings.light {
            Light::Auto => ctx.system_theme() == Some(egui::Theme::Dark),
            l => l == Light::Dark,
        };
        self.colours = if dark { look::DARK } else { look::LIGHT };
        let c = self.colours;
        look::recolour(&ctx, &c);
        if let Some(w) = &self.watcher {
            w.look((self.watching || self.pop == Some(Pop::Work)) && ui.input(|i| i.focused));
        }
        // A press beside the small window closes it, before anything else hears of that press.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.shut = None;
        }

        let all = ui.max_rect();
        let p = ui.painter().clone();
        let m = self.step(ui, all, time, first);
        look::ground(&p, &c, all, m.light(all), 560.0);
        // Under everything else, so buttons on it still work.
        let strip = Rect::from_min_max(pos2(all.left() + RAIL * m.across, all.top()), pos2(all.right(), all.top() + 92.0));
        let drag = ui.interact(strip, ui.scope_id().with("strip"), Sense::click_and_drag());
        asks.drag |= drag.drag_started();
        asks.maximise |= drag.double_clicked();
        if self.updated.is_some() {
            self.whats_new(ui);
        }
        ui.input(|i| i.modifiers.command && i.key_pressed(Key::K)).then(|| {
            self.shut = None;
            self.act(ui, Do::Pop(Pop::Search));
        });
        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        if ui.input(|i| i.pointer.any_pressed()) {
            self.shut = None;
        }

        let mut wish = None;
        self.large_things(ui, all, &m, time, &mut wish);
        let note;
        if let Some(d) = self.desk {
            let right = Rect::from_min_max(pos2(all.left() + RAIL + 20.0, all.top()), pos2(all.right() - 20.0, all.bottom()));
            let end = self.top(ui, right, all, &m, asks, &mut wish);
            let start = self.modes(ui, right, d, &mut wish);
            let head = Rect::from_min_max(pos2(start, right.top() + 18.0), pos2(end, right.top() + 66.0));
            let body = frame::body(all);
            ui.scope_builder(egui::UiBuilder::new().max_rect(all).id_salt(d as usize), |ui| {
                ui.set_opacity(m.seen(frame::Spot::Desk));
                editor(ui, d, body, head);
            });
            note = pos2(body.center().x, body.bottom() - 104.0);
        } else {
            let right = Rect::from_min_max(pos2(all.left() + if self.watching { RAIL + 34.0 } else { 44.0 }, all.top()), pos2(all.right() - 34.0, all.bottom()));
            if self.watching {
                self.watch(ui, right, time, &mut wish);
            }
            self.top(ui, right, all, &m, asks, &mut wish);
            note = pos2(all.center().x, all.bottom() - if m.spot == frame::Spot::Home { 140.0 } else { 26.0 });
        }
        self.bar(ui, all, &m, &mut wish);
        self.pops(ui, all, &m, time, &mut wish);
        self.note(ui, note, time);
        if let Some(w) = wish {
            self.act(ui, w);
        } else if escape {
            if self.pop.is_some() || self.claude_card {
                (self.pop, self.claude_card) = (None, false);
            } else if self.desk.is_none() && (self.watching || self.making) {
                self.act(ui, Do::Home);
            }
        }
    }

    /// Remember what is open, and hear whether another project should be.
    fn keep_track(&mut self, ui: &Ui, time: f64) {
        if self.demo || self.guest {
            return;
        }
        let Some(s) = self.scene.clone() else { return };
        if self.recent.first().is_none_or(|r| r.folder != self.project || r.scene != s) {
            let now = project::Recent { folder: self.project.clone(), scene: s.clone(), time: project::now() };
            self.recent.retain(|r| r.folder != self.project);
            self.recent.insert(0, now);
            project::remember(&self.project, &s);
        }
        let back = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))));
        // There may be a new clip whenever somebody comes back, and now and then while AI works.
        if self.desk.is_none() && !self.making && (back || time - self.looked_for_clips > 10.0) {
            self.looked_for_clips = time;
            self.look_for_clips(ui.ctx());
        }
        // A double click on a project while this window is open. Whether that brings the window to the front is up to
        // Windows, so a thread looks for it. It costs the window nothing.
        if !std::mem::replace(&mut self.listens, true) {
            let (send, ctx) = (self.send.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(700));
                    if let Some(f) = project::asked_for() {
                        if send.send(News::Project(Some(f))).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }
            });
        }
    }

    /// The open scene as it looks right now, for the homepage.
    pub fn keep_picture(&mut self, ctx: &egui::Context, scene: &str, width: u32, height: u32, rgba: Vec<u8>) {
        let Some(i) = image::RgbaImage::from_raw(width, height, rgba) else { return };
        let small = 1280.0 / (width.max(1280)) as f32;
        let i = image::DynamicImage::from(image::imageops::thumbnail(&i, (width as f32 * small) as u32, (height as f32 * small) as u32)).to_rgb8();
        self.faces.insert((self.project.clone(), scene.into()), Some(look::rgb_texture(ctx, scene, &i)));
        if self.demo {
            return;
        }
        let file = project::picture(&self.project, scene);
        self.writing = Writing(Some(std::thread::spawn(move || {
            let mut jpg = vec![];
            let made = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 86).encode_image(&i).map_err(|e| e.to_string());
            let kept = made.and_then(|()| std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|()| std::fs::write(&file, jpg)).map_err(|e| e.to_string()));
            if let Err(e) = kept {
                pc::log(&e);
            }
        })));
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

// What lies in the small windows.
impl Home {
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
    fn row(&mut self, ui: &Ui, r: Rect, path: &str, name: &str, about: &str, on: bool) -> bool {
        self.row_with(ui, r, path, None, name, about, on)
    }

    /// The same with a picture instead of the icon.
    #[allow(clippy::too_many_arguments)]
    fn row_with(&mut self, ui: &Ui, r: Rect, path: &str, picture: Option<&frame::Shown>, name: &str, about: &str, on: bool) -> bool {
        let (p, c) = (ui.painter(), self.colours);
        let a = look::tap(ui, name, r);
        let lit = look::lit(ui, &a);
        p.rect_filled(r, look::round(20.0), if on { look::hover(&c, c.fill, lit) } else { c.fill.gamma_multiply(lit) });
        let side = (r.height() - 12.0).min(50.0);
        let tile = Rect::from_center_size(pos2(r.left() + 12.0 + side * 0.5, r.center().y), Vec2::splat(side));
        match picture {
            Some(s) => self.fill(ui, s, tile, side * 0.3, 1.0),
            None => look::tile(p, &c, tile, path, if on || lit > 0.5 { HOT } else { Color32::WHITE }),
        }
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

    fn small_tile(&self, ui: &Ui, q: Rect, path: &str, name: &str) -> bool {
        let (p, c) = (ui.painter(), self.colours);
        let a = look::tap(ui, name, q);
        p.rect_filled(q, look::round(18.0), look::hover(&c, c.fill, look::lit(ui, &a)));
        look::icon(p, path, pos2(q.left() + 26.0, q.center().y), 20.0, 1.7, c.ink);
        look::text(p, pos2(q.left() + 48.0, q.center().y), Align2::LEFT_CENTER, name, 16.0, 500.0, c.ink);
        look::focus(p, &a, q, 18.0);
        a.clicked()
    }

    fn small_head(&self, ui: &Ui, r: Rect, y: f32, words: &str) -> f32 {
        look::text(ui.painter(), pos2(r.left() + 12.0, y), Align2::LEFT_TOP, words, 15.0, 400.0, self.colours.muted).bottom() + 8.0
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
        y = self.small_head(ui, r, y + 78.0, "New games");
        let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 54.0));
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
        y = self.small_head(ui, r, row.bottom() + 24.0, "Your project");
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 118.0));
        p.rect_filled(q, look::round(20.0), c.fill);
        let name = project::name(&self.project);
        look::short(&p, pos2(q.left() + 18.0, q.top() + 24.0), &name, 17.0, 500.0, c.ink, q.width() - 36.0);
        look::short(&p, pos2(q.left() + 18.0, q.top() + 46.0), &self.project.display().to_string(), 14.0, 400.0, c.muted, q.width() - 36.0);
        let card = Palette { fill: c.panel, ..c };
        let (a, b) = look::pill(ui, &card, pos2(q.left() + 14.0, q.bottom() - 50.0), false, 38.0, Kind::Plain, None, "Show the folder");
        if a.clicked() {
            pc::show(&self.project.display().to_string());
        }
        if look::pill(ui, &card, pos2(b.right() + 8.0, b.top()), false, 38.0, Kind::Plain, None, "Open another one").0.clicked() {
            *wish = Some(Do::Pop(Pop::Projects));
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
        add(icon::SPARK, "Create something new", "Turn the dials until they say what you want", Do::Make);
        add(icon::PLUS, "Empty scene", "A player and an open meadow", game("blank", false));
        add(icon::GAMES, "Starter games", "Small games that already play", Do::Shelf(1));
        add(icon::FOLDER, "Open a scene", "Yours, and the ones that come with Railshot", Do::Shelf(2));
        add(icon::PLAY, "Play", "Try the open scene", Do::Want(Want::Play));
        add(icon::DOWNLOAD, "Export your game", "A program with your name and icon, for friends or for Steam", Do::Want(Want::Export { roblox: false }));
        add(icon::FOLDER, "Open a project", "A .railshot file, a folder, or one that was open before", Do::Pop(Pop::Projects));
        add(icon::IMPORT, "Import a model", "GLB, FBX, OBJ, STL or a 3D Builds export", Do::Import);
        add(icon::PEOPLE, "New character", "Choose the face, hair and clothes yourself", Do::Want(Want::NewCharacter));
        add(icon::CUBE, "Roblox place", "Bring in an .rbxl or .rbxlx file", Do::Want(Want::BringRoblox));
        add(icon::CUBE, "Export to Roblox", "Make a place of the open scene, or send it to Roblox", Do::Want(Want::Export { roblox: true }));
        add(icon::IMPORT, "Unreal Engine project", "Bring your own game over, or make its usmap", Do::Desk(Desk::Unreal));
        add(icon::MUSIC, "Music and sound studio", "Instruments, notes and a mixer", Do::Desk(Desk::Music));
        add(icon::SCENE, "Editor", "Build and change scenes by hand", Do::Desk(Desk::Scene));
        add(icon::EYE, "Watch AI work", "Live pictures of everything it tries", Do::Watch);
        add(icon::PLUG, "Connect to Claude", "So that it can build in Railshot", Do::Connect);
        add(icon::STAR, "What is new", "The patch notes of this version and all before it", Do::Notes);
        add(icon::GEAR, "Settings", "Dark and light colours, project folder, updates, and AI with Blender", Do::Pop(Pop::Settings));
        for (i, j) in JOBS.iter().enumerate() {
            add(j.icon, j.name, &format!("Ask your AI. {}", j.about), Do::Job(i));
        }
        for g in &GAMES {
            add(icon::GAMES, g.name, &format!("Play this starter game. {}", g.about), game(g.id, true));
        }
        for (s, _) in &self.scenes {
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
        let own = upper(self.find.trim());
        if own.is_empty() {
            return all;
        }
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

// Watching AI tools.
impl Home {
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
        if let Some(t) = look::theme_picture(ui.ctx(), "rainy-neon") {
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
                    _ => *wish = Some(Do::Make),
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
        Home { find: find.into(), scenes: vec![("old-town".into(), 0)], ..Home::demo("", false, PathBuf::new()) }
    }

    /// The program in a window that nobody sees.
    struct Bench {
        ctx: egui::Context,
        home: Home,
        time: f64,
        /// The editor that was painted last, with its places.
        editor: Option<(Desk, Rect, Rect)>,
    }
    impl Bench {
        fn new(scene: &str) -> Self {
            let ctx = egui::Context::default();
            look::dress(&ctx);
            let mut b = Self { ctx, home: Home::demo(scene, false, PathBuf::new()), time: 1.0, editor: None };
            b.frame(vec![]);
            b.frame(vec![]);
            b
        }
        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 1.0 / 30.0;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(self.time), events, focused: true, ..Default::default() };
            self.editor = None;
            // egui complains in debug builds when nobody takes its pictures.
            self.ctx.run_ui(input, |ui| self.home.show(ui, &mut Asks::default(), &mut |_, d, body, head| self.editor = Some((d, body, head)))).textures_delta.clear();
        }
        fn wait(&mut self, seconds: f32) {
            (0..(seconds * 30.0) as usize).for_each(|_| self.frame(vec![]));
        }
        fn press(&mut self, x: f32, y: f32) {
            let at = pos2(x, y);
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(at)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(vec![]);
        }
        fn key(&mut self, key: Key, modifiers: egui::Modifiers) {
            self.frame(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            self.frame(vec![egui::Event::ModifiersChanged(Default::default())]);
            self.frame(vec![]);
        }
        fn places(&self) -> (bool, bool, Option<Desk>, Option<Pop>) {
            (self.home.making, self.home.watching, self.home.desk, self.home.pop)
        }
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
            ("roblox", "Roblox place"),
            ("unreal", "Unreal Engine project"),
            (".railshot", "Open a project"),
        ] {
            assert_eq!(home(words).found()[0].1, first, "{words}");
        }
        // Anything else becomes a sentence, whatever the first letter is.
        assert_eq!(home("a flying whale").found()[0].3, Do::Sentence("A flying whale".into()));
        assert_eq!(home("élan").found()[0].1, "\u{201c}Élan\u{201d}");
        assert!(!home("").found().is_empty());
    }

    #[test]
    fn every_page_has_a_place_in_the_bar_and_a_name() {
        for d in Desk::ALL {
            assert_eq!(GROUPS.iter().flat_map(|g| g.desks).filter(|o| o.0 == d).count(), 1, "{d:?}");
            assert_eq!(Desk::find(d.name()), Some(d));
        }
        // Names from before, and those of whole groups.
        for (name, d) in [("menus", Desk::Menus), ("ui", Desk::Menus), ("world", Desk::Scene), ("Looks", Desk::Looks), ("assets", Desk::Assets), ("roblox", Desk::Scripts)] {
            assert_eq!(Desk::find(name), Some(d), "{name}");
        }
        assert_eq!(Desk::find("nothing"), None);
    }

    #[test]
    fn the_bar_leads_everywhere_and_the_r_home_again() {
        let mut b = Bench::new("");
        assert_eq!(b.places(), (false, false, None, None));
        b.press(236.0 + 92.0, 832.0);
        assert_eq!(b.places().2, Some(Desk::Characters));
        // On the way there the editor is there already, at its final place, so that its picture is made only once.
        let (_, body, head) = b.editor.unwrap();
        b.wait(1.5);
        assert_eq!(b.editor.unwrap().1, body);
        assert!(head.left() >= RAIL && head.right() < 1100.0 && head.width() > 300.0, "{head:?}");
        // The bar stands at the left now.
        b.press(68.0, 233.0);
        assert_eq!(b.places().2, Some(Desk::Scene));
        b.press(68.0, 46.0);
        b.wait(1.5);
        assert_eq!(b.places(), (false, false, None, None));
        b.press(720.0, 822.0);
        b.wait(1.5);
        assert!(b.home.making);
        b.key(Key::Escape, Default::default());
        assert!(!b.home.making);
    }

    #[test]
    fn a_group_remembers_its_page_and_the_row_changes_it() {
        let mut b = Bench::new("");
        b.home.open(Some(Desk::Scene));
        b.wait(1.5);
        let before = b.editor.unwrap().2.left();
        let (mut x, mut seen) = (RAIL + 30.0, BTreeSet::new());
        while x < before {
            b.press(x, 42.0);
            seen.insert(format!("{:?}", b.home.desk.unwrap()));
            x += 12.0;
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["Graphics", "Land", "Looks", "Map", "Scene", "Scripts"]);
        b.home.open(Some(Desk::Land));
        b.home.open(Some(Desk::Effects));
        b.wait(0.2);
        b.press(68.0, 233.0);
        assert_eq!(b.home.desk, Some(Desk::Land));
    }

    #[test]
    fn small_windows_open_and_close_with_their_button() {
        let mut b = Bench::new("desk=0");
        b.wait(0.2);
        let at = b.home.under["export"].center();
        b.press(at.x, at.y);
        assert_eq!(b.home.pop, Some(Pop::Export));
        b.press(at.x, at.y);
        assert_eq!(b.home.pop, None, "the second press closes it and doesn't open it again");
        b.press(at.x, at.y);
        assert_eq!(b.home.pop, Some(Pop::Export));
        b.press(700.0, 600.0);
        assert_eq!(b.home.pop, None);
        b.key(Key::K, egui::Modifiers::COMMAND);
        assert_eq!(b.home.pop, Some(Pop::Search));
        b.key(Key::Escape, Default::default());
        assert_eq!((b.home.pop, b.home.desk), (None, Some(Desk::Scene)));
    }

    /// Everything on the homepage, on the page with the dials and in every small window. A lock taken twice would stop it here.
    #[test]
    fn every_button_of_the_homepage_can_be_pressed() {
        for start in ["", "games", "scenes", "make", "make,job=1", "make,job=5", "settings", "find=", "export", "import", "projects", "busy,work", "clips", "clips,allclips", "pick=0", "pick=2", "watch", "off,card", "update", "none"] {
            let mut pressed = BTreeSet::new();
            for round in 0..140 {
                let mut b = Bench::new(start);
                b.home.scenes = vec![("red-moor".into(), 5), ("mine".into(), 3)];
                b.wait(0.1);
                let all: Vec<Pos2> = b.ctx.viewport(|v| {
                    let all = v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter());
                    all.filter(|w| w.sense.interactive() && w.enabled && w.interact_rect.is_positive() && w.interact_rect.area() < 300_000.0).map(|w| w.interact_rect.center()).collect()
                });
                let Some(at) = all.into_iter().find(|at| !pressed.contains(&(at.x as i32 / 5, at.y as i32 / 5))) else { break };
                pressed.insert((at.x as i32 / 5, at.y as i32 / 5));
                // Pages on the internet and folders stay closed.
                if start == "none" || start == "settings" && round > 200 {
                    continue;
                }
                b.press(at.x, at.y);
                b.wait(0.1);
            }
            assert!(pressed.len() > 12, "'{start}' only has {} buttons", pressed.len());
        }
    }

    #[test]
    fn whats_new_shows_once_and_goes_away() {
        let mut b = Bench::new("updated=0.2.0");
        assert!(b.home.updated.is_some());
        // From now on the next start won't show it, however this one ends.
        assert_eq!(b.home.settings.seen.as_deref(), Some(pc::VERSION));
        b.home.making = true;
        b.key(Key::Escape, Default::default());
        assert!(b.home.updated.is_none() && b.home.making, "Escape closes only what is in front");
    }

    #[test]
    fn dials_turn_both_ways_and_change_the_sentence() {
        let mut h = home("");
        let theme = h.dials().iter().position(|d| d.name == "Theme").unwrap() + 1;
        h.turn(theme, -1);
        assert_eq!((h.points["Theme"], h.turned["Theme"]), (22, -1.0));
        assert!(h.sentence().contains("a world of big pixels"));
        h.own = Some("Mine".into());
        assert_eq!(h.sentence(), "Mine");
        // Another job keeps the theme.
        h.turn(0, 2);
        assert!(h.sentence().starts_with("Make my scene look like a world of big pixels"));
        h.turn(0, -3);
        assert!(h.sentence().starts_with("Play it from start to end"));
    }
}

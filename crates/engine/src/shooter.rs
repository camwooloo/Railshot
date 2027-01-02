//! The tactical shooter, in the crate `valengine`, as a game in our window. Here is only what joins the two:
//! the keys and the mouse, the sound, the time, and what AI tools ask of it. Nothing of it runs or is loaded until somebody opens it.

pub mod air;
pub mod arms;
pub mod display;
pub mod own;
pub mod pack;
pub mod range;

use kira::backend::DefaultBackend;
use kira::sound::{Sound, SoundData};
use kira::{AudioManager, AudioManagerSettings, Frame, info::Info};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use valengine::app::host::Host;
use valengine::app::input::Input;
use valengine::app::jobs::Later;
use valengine::app::menu::{COLLECTION, Cursor, Shelf, typing::Clipboard};
use valengine::app::{App, Options, Play};
use valengine::audio::mixer::{self, Output};
use valengine::modes::ranks::RANKS;
use valengine::settings::Settings;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::window::{CursorIcon, Window};

/// What its materials need from the graphics card, where there is one that has it.
pub const WANTS: wgpu::Features = valengine::render::gpu::NEEDS.union(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);
/// The main menu, and the place without any map.
pub const MENU: &str = "Menu";
/// The scene that is open in Railshot, as a place for the shooter.
pub const SCENE: &str = "Scene";
/// Steps of a try without a window.
const STEP: Duration = Duration::from_micros(15_625);

/// Where to begin, and with what.
#[derive(Clone, Debug, Default)]
pub struct Start {
    /// Another folder with maps and weapons, or its `data` folder. Empty: our own.
    pub folder: PathBuf,
    /// The name of a map, or `Menu`, `Skins`, `Rhythm` or `Scene`.
    pub map: String,
    /// The file made from the open scene, for `Scene`.
    pub scene: PathBuf,
    /// So many bots in a free game.
    pub bots: u32,
    /// Where the map has no room for it, it is a free game.
    pub play: Play,
    /// How good the bots are: 0 to 8. None: as the last time.
    pub rank: Option<u32>,
    /// Kills that win a deathmatch.
    pub goal: Option<u32>,
    /// Rounds that win a match with two sides, and who begins with the charge.
    pub rounds: Option<u32>,
    pub side: Option<First>,
    /// Its files were made by `pack`.
    pub ours: bool,
    /// One of our skins for all of our weapons. None: what each wore the last time.
    pub skin: Option<String>,
}

/// What is played.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Two sides of five: plant and defuse, in rounds, with money and a shop.
    #[default]
    Rounds,
    /// Each against all.
    Deathmatch,
    /// A few bots and no match.
    Free,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Rounds, Self::Deathmatch, Self::Free];
    /// As an AI tool or a scene file says it.
    pub fn called(name: &str) -> Result<Self, String> {
        serde_json::from_value(json!(name.to_lowercase())).map_err(|_| format!("there is no mode '{name}'. There are: rounds, deathmatch, free"))
    }
    fn play(self) -> Play {
        match self {
            Self::Rounds => Play::Rounds,
            Self::Deathmatch => Play::Deathmatch,
            Self::Free => Play::Free,
        }
    }
}

/// Which side whoever plays is on first.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum First {
    #[default]
    Chance,
    Attack,
    Defend,
}

impl First {
    pub const ALL: [Self; 3] = [Self::Chance, Self::Attack, Self::Defend];
    pub fn called(name: &str) -> Result<Self, String> {
        serde_json::from_value(json!(name.to_lowercase())).map_err(|_| format!("there is no side '{name}'. There are: chance, attack, defend"))
    }
}

/// In a scene whose game is a tactical shooter: what Play begins with. Whoever plays can change it in the menu there.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub mode: Mode,
    /// Rounds that win the match, 2 to 13.
    pub rounds: u32,
    pub side: First,
    /// Kills that win a deathmatch, 5 to 100.
    pub kills: u32,
    /// In a free game, up to 10.
    pub bots: u32,
    /// How good they are, by the name of their rank.
    pub rank: String,
    /// For all weapons and the knife. Empty: what each wore the last time.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skin: String,
}

impl Default for Rules {
    fn default() -> Self {
        Self { mode: Mode::Rounds, rounds: 5, side: First::Chance, kills: 40, bots: 4, rank: "Easy".into(), skin: String::new() }
    }
}

impl Rules {
    pub fn check(&self) -> Result<(), String> {
        rank_called(&self.rank)?;
        let within = |name: &str, n: u32, low: u32, high: u32| if (low..=high).contains(&n) { Ok(()) } else { Err(format!("'{name}' of the shooter goes from {low} to {high}")) };
        within("rounds", self.rounds, 2, 13)?;
        within("kills", self.kills, 5, 100)?;
        within("bots", self.bots, 0, 10)
    }
    /// On this place.
    pub fn start(&self, map: &str) -> Start {
        let skin = Some(self.skin.clone()).filter(|s| !s.is_empty());
        Start { map: map.into(), ours: true, play: self.mode.play(), bots: self.bots, rank: rank_called(&self.rank).ok(), goal: Some(self.kills), rounds: Some(self.rounds), side: Some(self.side), skin, ..Default::default() }
    }
}

pub fn rank_called(name: &str) -> Result<u32, String> {
    ranks().position(|n| n.eq_ignore_ascii_case(name)).map(|k| k as u32).ok_or_else(|| format!("there is no rank '{name}'. There are: {}", ranks().collect::<Vec<_>>().join(", ")))
}

/// The names of the ranks, from the calmest bots to the best.
pub fn ranks() -> impl Iterator<Item = &'static str> {
    RANKS.iter().map(|r| r.name)
}

/// The data folder in what somebody has chosen: itself, or the one inside.
fn data_in(folder: &Path) -> Result<PathBuf, String> {
    let has = |d: &Path| d.join("Game.hud").is_file() || d.join("WeaponStats.txt").is_file() || !App::maps_in(d).is_empty();
    let inside = folder.join("data");
    [inside, folder.into()].into_iter().find(|d| has(d)).ok_or(format!("{} has no maps and no display in it", folder.display()))
}

/// Time for the whole shooter. It stands still while nobody looks, and goes on in steps for AI tools.
struct Time(Mutex<(Duration, Option<Instant>)>);

impl Time {
    fn now(&self) -> Duration {
        let t = self.0.lock().unwrap_or_else(|e| e.into_inner());
        t.0 + t.1.map_or(Duration::ZERO, |s| s.elapsed())
    }
    fn run(&self, on: bool) {
        let now = self.now();
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = (now, on.then(Instant::now));
    }
    fn add(&self, d: Duration) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).0 += d;
    }
}

/// Everything that is heard, in one stream that never ends. The sound card may want another rate.
struct Stream {
    from: Output,
    block: Vec<[f32; 2]>,
    /// Between which two of them we are.
    at: f64,
    last: [f32; 2],
}

impl Stream {
    fn next(&mut self, step: f64) -> Frame {
        while self.at >= self.block.len() as f64 {
            self.at -= self.block.len() as f64;
            self.last = self.block.last().copied().unwrap_or_default();
            self.block.resize(64, [0.0; 2]);
            self.from.fill(&mut self.block);
        }
        let i = self.at as usize;
        let (a, b) = (if i == 0 { self.last } else { self.block[i - 1] }, self.block[i]);
        let part = (self.at - i as f64) as f32;
        self.at += step;
        Frame { left: a[0] + (b[0] - a[0]) * part, right: a[1] + (b[1] - a[1]) * part }
    }
}

impl Sound for Stream {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let step = dt * f64::from(mixer::RATE);
        out.iter_mut().for_each(|f| *f = self.next(step));
    }
    fn finished(&self) -> bool {
        false
    }
}

impl SoundData for Stream {
    type Error = std::convert::Infallible;
    type Handle = ();
    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Self::Error> {
        Ok((Box::new(self), ()))
    }
}

/// The clipboard of the computer, for the codes of crosshairs.
struct Shared(egui_winit::clipboard::Clipboard);

impl Clipboard for Shared {
    fn read(&mut self) -> Option<String> {
        self.0.get()
    }
    fn write(&mut self, text: &str) {
        self.0.set_text(text.into());
    }
}

/// What only the window of the computer can do for the rhythm room.
struct Desktop(Arc<Window>);

#[cfg(windows)]
impl Host for Desktop {
    fn choose_video(&self) -> Later<Option<PathBuf>> {
        let ask = rfd::FileDialog::new().set_parent(&*self.0).set_title("Choose the video of the song");
        let ask = ask.add_filter("Videos", &["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv"]).add_filter("All files", &["*"]);
        Later::new(move || ask.pick_file())
    }
    fn show_folder(&self, folder: &Path) {
        let _ = std::process::Command::new("explorer.exe").arg(folder).spawn();
    }
    fn recycle(&self, file: &Path) -> bool {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW};
        // A list of files that ends with nothing. Without the whole path it would be gone for good.
        if !file.is_absolute() {
            return false;
        }
        let names: Vec<u16> = file.as_os_str().encode_wide().chain([0, 0]).collect();
        let mut wish = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: windows::core::PCWSTR(names.as_ptr()),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING).0 as u16,
            ..Default::default()
        };
        // SAFETY: the names live until the call is over.
        unsafe { SHFileOperationW(&mut wish) == 0 && !wish.fAnyOperationsAborted.as_bool() }
    }
}

#[cfg(not(windows))]
impl Host for Desktop {
    fn choose_video(&self) -> Later<Option<PathBuf>> {
        Later::default()
    }
    fn show_folder(&self, folder: &Path) {
        eprintln!("{} is not shown on this system, with the window {:?}", folder.display(), self.0.id());
    }
    fn recycle(&self, _: &Path) -> bool {
        false
    }
}

/// What has to happen after a frame.
#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    GoOn,
    /// Another place, which takes a moment to open.
    Move,
    Leave,
}

pub struct Shooter {
    app: App,
    options: Options,
    time: Arc<Time>,
    hands: Input,
    /// Let go since the last frame. They count as held for one frame, however short the press was.
    let_go: Vec<usize>,
    /// Less than a count of the mouse.
    rest: [f64; 2],
    settings_file: PathBuf,
    /// Silent without one.
    speakers: Option<AudioManager<DefaultBackend>>,
    /// None: nobody is there to ask.
    window: Option<Arc<Window>>,
    alone: bool,
    /// What of the open scene did not come along.
    pub notes: Vec<String>,
}

/// Letters as they are in Windows, or others that are free.
fn font(names: &[&str]) -> Option<Arc<[u8]>> {
    let folder = std::env::var_os("WINDIR").map_or("C:\\Windows".into(), PathBuf::from).join("Fonts");
    names.iter().find_map(|n| std::fs::read(folder.join(n)).ok()).map(Into::into)
}

fn plain_font() -> Option<Arc<[u8]>> {
    egui::FontDefinitions::default().font_data.get("Ubuntu-Light").map(|f| f.font.as_ref().as_ref().into())
}

fn open(r: &crate::render::Renderer, size: (u32, u32), options: &Options, settings: Settings, speakers: &mut Option<AudioManager<DefaultBackend>>, time: &Arc<Time>, window: Option<&Arc<Window>>) -> App {
    let (device, queue, format) = r.gear();
    let player = speakers.as_mut().and_then(|m| {
        let t = time.clone();
        let (player, from) = mixer::mixer(Box::new(move || t.now().as_secs_f64()), 1);
        m.play(Stream { from, block: vec![], at: 0.0, last: [0.0; 2] }).ok().map(|()| player)
    });
    let mut app = App::new(device, queue, format, size, options.clone(), settings, player, time.now().as_secs_f64());
    if let Some(w) = window {
        app.set_host(Box::new(Desktop(w.clone())));
        // SAFETY: it gets no handle that could go away.
        app.set_clipboard(Box::new(Shared(unsafe { egui_winit::clipboard::Clipboard::new(None) })));
    }
    app
}

impl Shooter {
    /// `own`: the folder of whoever plays. `alone`: without a window and sound, and the time goes on only when somebody asks.
    pub fn new(r: &crate::render::Renderer, size: (u32, u32), start: &Start, own: &Path, window: Option<Arc<Window>>, mute: bool) -> Result<Self, String> {
        let alone = window.is_none();
        if !r.gear().0.features().contains(valengine::render::gpu::NEEDS) {
            return Err("this graphics card lacks something that the shooter draws with".into());
        }
        let data = data_in(&start.folder)?;
        let map = match &*start.map {
            "" if start.ours => SCENE,
            "" => MENU,
            m => m,
        };
        if ![MENU, SCENE, "Skins", "Rhythm"].contains(&map) && !data.join(format!("{map}.map")).is_file() {
            return Err(format!("there is no map '{map}'. There are: {}", App::maps_in(&data).join(", ")));
        }
        let text = font(&["segoeui.ttf"]).or_else(plain_font).ok_or("there are no letters to write with")?;
        let bold = font(&["segoeuib.ttf"]).unwrap_or_else(|| text.clone());
        let symbols = ["seguisym.ttf", "YuGothM.ttc"].iter().filter_map(|n| font(&[n])).collect();
        let time = Arc::new(Time(Mutex::new((Duration::from_secs(1000), None))));
        time.run(!alone);
        let clock = time.clone();
        // The reader of the installed game is never started from here: it writes over files of the folder, which may be the
        // only ones there are. Without a folder for it, the app says that it wasn't found.
        let home = PathBuf::new();
        let usual = data.parent().unwrap_or(&data).to_path_buf();
        let options = Options {
            map: if map == SCENE { start.scene.clone() } else { data.join(format!("{map}.map")) },
            home,
            data,
            own_weapons: start.ours,
            bots: start.bots,
            version: concat!("Railshot ", env!("CARGO_PKG_VERSION")).into(),
            weapon: String::new(),
            agent: String::new(),
            seed: None,
            waits: alone,
            clock: Some(Arc::new(move || clock.now())),
            keeps: !alone,
            play: start.play,
            font: text,
            symbols,
            bold,
            numbers: font(&["impact.ttf"]).unwrap_or_else(|| Arc::from([])),
        };
        let settings_file = own.join("shooter.ini");
        let mut settings = Settings::default();
        if !settings.load(&settings_file) {
            // The first time, those beside another folder.
            for place in ["settings.ini", "play/settings.ini"] {
                if settings.load(&usual.join(place)) {
                    break;
                }
            }
        }
        if let Some(r) = start.rank {
            settings.bots_rank = r.min(RANKS.len() as u32 - 1) as f32;
        }
        if let Some(g) = start.goal {
            settings.deathmatch_goal = g.clamp(5, 100) as f32;
        }
        if let Some(r) = start.rounds {
            settings.rounds_goal = r.clamp(2, 13) as f32;
        }
        if let Some(s) = start.side {
            settings.rounds_side = s as u8 as f32;
        }
        let mut speakers = if alone || mute { None } else { AudioManager::new(AudioManagerSettings::default()).ok() };
        let app = open(r, size, &options, settings, &mut speakers, &time, window.as_ref());
        let mut s = Self { app, options, time, hands: Input::default(), let_go: vec![], rest: [0.0; 2], settings_file, speakers, window, alone, notes: vec![] };
        s.begin();
        if let (true, Some(skin)) = (start.ours, &start.skin) {
            s.wear(skin)?;
        }
        Ok(s)
    }

    fn begin(&mut self) {
        if self.app.place() == MENU {
            self.app.open_page(0, 0);
        }
    }

    /// Puts one of our skins on all of our weapons. Without letters: none.
    fn wear(&mut self, skin: &str) -> Result<(), String> {
        for w in arms::GUNS.iter().map(|g| g.name).chain([arms::KNIFE]) {
            let color = if skin.is_empty() { String::new() } else { pack::skin_called(w, skin) };
            if !skin.is_empty() && self.app.find_skin(w, &color).is_none() {
                return Err(format!("there is no skin '{skin}'. There are: {}", self.skins_of(w).join(", ")));
            }
            self.app.use_weapon(w, &color, false);
        }
        Ok(())
    }
    fn skins_of(&mut self, weapon: &str) -> Vec<String> {
        self.app.skins_of(weapon).iter().map(|s| s.color.rsplit_once("--").map_or(&*s.color, |c| c.1).to_string()).collect()
    }

    /// The place that was chosen in this one.
    pub fn move_on(&mut self, r: &crate::render::Renderer, size: (u32, u32)) {
        let Some(next) = self.app.next.take() else { return };
        if self.options.map.file_stem().is_none_or(|n| *n != *next.map) {
            self.options.map = self.options.data.join(format!("{}.map", next.map));
        }
        self.options.weapon.clear();
        self.options.waits = self.alone;
        self.options.play = Play::Free;
        self.app.close();
        let settings = self.app.settings.clone();
        self.save();
        // What is being read from the game goes on.
        let mut app = open(r, size, &self.options, settings, &mut self.speakers, &self.time, self.window.as_ref());
        std::mem::swap(&mut app.carried, &mut self.app.carried);
        app.dpi = self.app.dpi;
        self.app = app;
        self.begin();
    }

    fn save(&self) {
        if self.alone {
            return;
        }
        let _ = self.settings_file.parent().map(std::fs::create_dir_all);
        if let Err(e) = self.app.settings.save(&self.settings_file) {
            eprintln!("the settings of the shooter could not be saved: {e}");
        }
    }
    /// Before it goes.
    pub fn close(&mut self) {
        self.app.close();
        self.save();
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 {
            self.app.resize(w, h);
        }
    }
    /// Somebody opens or hides the window.
    pub fn set_alone(&mut self, alone: bool) {
        (self.alone, self.hands) = (alone, Input::default());
        self.time.run(!alone);
    }

    fn hold(&mut self, key: usize, down: bool) {
        if down {
            self.let_go.retain(|k| *k != key);
            self.hands.down[key] = true;
        } else {
            self.let_go.push(key);
        }
    }
    fn key(&mut self, event: &KeyEvent) {
        let down = event.state == ElementState::Pressed;
        if let Some(key) = windows_key(event).filter(|_| !event.repeat || self.app.types()) {
            self.hold(key, down);
        }
        // A key that was already held does not start a search.
        if down && (!event.repeat || self.app.types()) {
            self.hands.text.extend(event.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control()));
        }
    }
    pub fn event(&mut self, event: &WindowEvent, pixels_per_point: f32) {
        self.app.dpi = pixels_per_point;
        match event {
            WindowEvent::KeyboardInput { event, .. } => self.key(event),
            WindowEvent::CursorMoved { position, .. } => self.hands.pointer = Some([position.x as f32, position.y as f32]),
            WindowEvent::CursorLeft { .. } => self.hands.pointer = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let key = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => 2,
                    MouseButton::Middle => 4,
                    MouseButton::Back => 5,
                    MouseButton::Forward => 6,
                    MouseButton::Other(_) => return,
                };
                self.hold(key, *state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let turns = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(at) => at.y as f32 / 40.0,
                };
                if turns != 0.0 {
                    self.hands.wheel[usize::from(turns < 0.0)] += turns.abs().ceil() as i32;
                }
            }
            WindowEvent::Focused(on) => {
                self.hands = Input { focused: *on, pointer: self.hands.pointer, ..Input::default() };
                self.let_go.clear();
            }
            _ => {}
        }
    }
    pub fn set_focus(&mut self, on: bool) {
        self.hands.focused = on;
    }
    pub fn mouse(&mut self, x: f64, y: f64) {
        for (i, d) in [x, y].into_iter().enumerate() {
            self.rest[i] += d;
            let whole = self.rest[i].trunc();
            self.hands.mouse[i] += whole as i32;
            self.rest[i] -= whole;
        }
    }

    /// None: the game holds the mouse.
    pub fn cursor(&self) -> Option<CursorIcon> {
        self.app.cursor().map(|c| match c {
            Cursor::Arrow => CursorIcon::Default,
            Cursor::Text => CursorIcon::Text,
            Cursor::Turn => CursorIcon::AllScroll,
            Cursor::Sides => CursorIcon::EwResize,
        })
    }
    /// The limit on frames that the player has chosen.
    pub fn cap(&self) -> Option<f32> {
        let s = &self.app.settings;
        Some(if self.app.ui.menu_open || self.app.is_opening() { s.menu_fps } else { s.game_fps }).filter(|f| *f >= 1.0)
    }
    pub fn vsync(&self) -> bool {
        self.app.settings.vsync > 0.0
    }

    pub fn frame(&mut self, window: &wgpu::TextureView) {
        // Either one of a pair: Shift, Ctrl and Alt.
        for (i, both) in [0xA0, 0xA2, 0xA4].into_iter().enumerate() {
            self.hands.down[0x10 + i] = self.hands.down[both] || self.hands.down[both + 1];
        }
        self.app.frame(window, &self.hands, self.time.now().as_secs_f64());
        for k in self.let_go.drain(..) {
            self.hands.down[k] = false;
        }
        (self.hands.mouse, self.hands.wheel) = ([0; 2], [0; 2]);
        self.hands.text.clear();
    }
    pub fn then(&mut self) -> Then {
        if self.app.next.is_some() {
            Then::Move
        } else if self.app.quit {
            Then::Leave
        } else {
            Then::GoOn
        }
    }

    pub fn report(&self) -> Value {
        let mut v = self.app.report();
        if !self.notes.is_empty() {
            v["left_out"] = json!(self.notes);
        }
        v
    }
    /// Play for a while without hands. `draw` gives every step its picture, which nobody looks at.
    pub fn play(&mut self, args: &Value, mut draw: impl FnMut(&mut Self) -> Result<(), String>) -> Result<Value, String> {
        let number = |k: &str| args[k].as_f64().map(|v| v as f32);
        let mut keys = vec![];
        for name in args["hold"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            keys.push(self.app.key_for(name).ok_or(format!("'{name}' is nothing the player can do"))?);
        }
        self.app.finish_opening(self.time.now().as_secs_f64());
        self.app.close_menus();
        if let Some(w) = args["weapon"].as_str() {
            let w = if w == "Melee" { valengine::app::KNIFE } else { w };
            if !self.options.data.join(format!("{w}.weapon")).is_file() {
                return Err(format!("there is no weapon '{w}'"));
            }
            let before = self.app.worn(w);
            let skin = args["skin"].as_str().map_or(&*before, |s| if s == "none" { "" } else { s });
            // Ours go by their plain names.
            let skin = if self.options.own_weapons && !skin.is_empty() && !skin.contains('/') { pack::skin_called(w, skin) } else { skin.into() };
            if !skin.is_empty() && self.app.find_skin(w, &skin).is_none() {
                return Err(format!("the {w} has no such skin. There are: {}", self.skins_of(w).join(", ")));
            }
            self.app.use_weapon(w, &skin, true);
        }
        if let Some(what) = args["buy"].as_str() {
            self.app.buy_by_name(what)?;
        }
        for (name, value) in args["settings"].as_object().into_iter().flatten() {
            self.app.set(name, value.as_f64().ok_or("settings are numbers")? as f32)?;
        }
        if let Some(n) = args["bots"].as_u64() {
            self.app.set_bots(n.min(20) as u32);
        }
        if let Some(s) = args["song"].as_str()
            && !self.app.play_song(s, args["from"].as_f64().unwrap_or(0.0))
        {
            return Err(format!("the song '{s}' can't be played here. Open the map Rhythm, and see the songs in get_shooter"));
        }
        self.app.look(number("yaw"), number("pitch"));
        let aims = match args["aim"].as_str() {
            Some("head") => Some(true),
            Some("body") => Some(false),
            Some("orbs") | None => None,
            Some(other) => return Err(format!("'aim' is head, body or orbs, not '{other}'")),
        };
        let orbs = args["aim"] == "orbs";
        match args["show"].as_str() {
            Some("buy") => self.app.ui.shop_open = true,
            Some(s) if s == "collection" || s.starts_with("collection/") => {
                let weapon = s.split_once('/').map_or("", |w| w.1).to_string();
                self.app.open_page(COLLECTION, 0);
                self.app.open_shelf(Shelf { color: self.app.worn(&weapon), weapon, ..Shelf::default() });
            }
            Some(s) => {
                let (page, sub) = s.split_once('/').map_or((s, None), |p| (p.0, Some(p.1)));
                let all = ["match", "weapons", "general", "controls", "crosshair", "video", "sound"];
                let known = all.iter().position(|p| *p == page).zip(sub.map_or(Some(None), |k| k.parse().ok().map(Some)));
                let (page, sub) = known.ok_or_else(|| format!("'show' is buy, collection, collection/WEAPON, {} or one of these with the number of a part, such as controls/1, not '{s}'", all.join(", ")))?;
                self.app.open_page(page, sub);
            }
            None => {}
        }
        let fire = self.app.key_for("fire").filter(|_| orbs);
        let steps = (number("seconds").unwrap_or(1.0).clamp(0.0, 30.0) / STEP.as_secs_f32()).ceil().max(1.0) as u32;
        self.time.run(false);
        self.hands = Input::default();
        for k in &keys {
            self.hands.down[*k] = true;
        }
        for k in 0..steps {
            // Effects grow older in the pictures, so one comes now and then. The rest would only cost time.
            let each = if steps > 640 { 48 } else { 8 };
            self.app.blind = !orbs && k % each != 0 && k + 2 < steps;
            if let Some(head) = aims {
                self.app.look_at_bot(head);
            }
            if orbs {
                let now = self.app.look_at_orb();
                if let Some(k) = fire {
                    self.hands.down[k] = now;
                }
            }
            self.time.add(STEP);
            draw(self)?;
        }
        self.hands = Input::default();
        // The list of who is ahead stays for the picture after this.
        if let Some(k) = self.app.key_for("scoreboard").filter(|k| self.alone && keys.contains(k)) {
            self.hands.down[k] = true;
        }
        self.time.run(!self.alone);
        Ok(self.report())
    }
    pub fn maps(&self) -> Value {
        json!(App::maps_in(&self.options.data))
    }
}

/// The number Windows gives a key, by the letter on it and not by its place.
#[cfg(windows)]
fn windows_key(event: &KeyEvent) -> Option<usize> {
    use winit::platform::scancode::PhysicalKeyExtScancode;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
    }
    const CODE_TO_KEY: u32 = 3;
    let code = event.physical_key.to_scancode()?;
    // SAFETY: it only looks a number up.
    let key = unsafe { MapVirtualKeyW(code, CODE_TO_KEY) } as usize;
    (1..256).contains(&key).then_some(key)
}

#[cfg(not(windows))]
fn windows_key(event: &KeyEvent) -> Option<usize> {
    use winit::keyboard::{KeyCode as K, PhysicalKey};
    let PhysicalKey::Code(code) = event.physical_key else { return None };
    let name = format!("{code:?}");
    if let Some(l) = name.strip_prefix("Key").or(name.strip_prefix("Digit")).filter(|l| l.len() == 1) {
        return Some(l.as_bytes()[0] as usize);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return Some(0x6F + n);
    }
    Some(match code {
        K::Escape => 0x1B,
        K::Space => 0x20,
        K::Tab => 0x09,
        K::Enter => 0x0D,
        K::Backspace => 0x08,
        K::Delete => 0x2E,
        K::ShiftLeft => 0xA0,
        K::ShiftRight => 0xA1,
        K::ControlLeft => 0xA2,
        K::ControlRight => 0xA3,
        K::AltLeft => 0xA4,
        K::AltRight => 0xA5,
        K::ArrowLeft => 0x25,
        K::ArrowUp => 0x26,
        K::ArrowRight => 0x27,
        K::ArrowDown => 0x28,
        K::Home => 0x24,
        K::End => 0x23,
        K::Comma => 0xBC,
        K::Period => 0xBE,
        _ => return None,
    })
}

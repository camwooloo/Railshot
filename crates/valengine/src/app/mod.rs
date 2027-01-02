//! The running game: owns every system and calls them in order, once per frame. Each group of methods lives in its own file, as in the
//! original. It knows nothing of windows: whoever has one gives it what the keys and the mouse did, and a picture to draw in.
mod abilities;
mod chat;
mod combat;
mod deathmatch;
mod drawing;
mod drills;
mod editor;
pub mod host;
mod hud;
pub mod hud_style;
pub mod input;
pub mod jobs;
mod loading;
mod loadout;
mod map_parts;
pub mod menu;
mod narration;
mod outside;
mod passages;
mod radar;
pub mod rhythm;
mod simulation;
pub mod sound;
mod spike_play;

use crate::abilities::own_view::OwnView;
use crate::abilities::view::{AbilityLook, AbilityView};
use crate::abilities::{AbilityInput, AbilityKit};
use crate::app::host::Host;
use crate::app::hud_style::HudStyle;
use crate::audio::Speaker;
use crate::audio::ambience::Ambience;
use crate::audio::mixer;
use crate::audio::narrator::Narrator;
use crate::audio::surfaces::SurfaceSounds;
use crate::bots::Bots;
use crate::bots::agents::AgentPool;
use crate::bots::draw::{BotLook, BotRenderer};
use crate::bots::pose::BotSkeleton;
use crate::maps::level::Level;
use crate::maps::map_use::MapUse;
use crate::maps::parts::{MapParts, PartState};
use crate::maps::ways::Ways;
use crate::math::{Vec3, length, vec3};
use crate::modes::game_mode::{FULL_LIFE, GameMode, RESPAWN_DELAY};
use crate::modes::narration::Narration;
use crate::modes::scoreboard::Scoreboard;
use crate::player::footsteps::Footsteps;
use crate::player::movement::{MovementSettings, Player};
use crate::random::Random;
use crate::render::glass::Glass;
use crate::render::model::Painting;
use crate::render::renderer::{Camera, Renderer};
use crate::render::scene::Scene;
use crate::render::sign::{Letters, Sign};
use crate::settings::Settings;
use crate::settings::keys::{Action, Toggle};
use crate::spike::view::{SpikeLook, SpikeView};
use crate::ui::countdown::Countdown;
use crate::ui::fonts::Fonts;
use crate::ui::game::art::{HudArt, HudSound};
use crate::ui::game::{GameHud, Item};
use crate::ui::painter::Painter;
use crate::weapons::hands::{Agent, Hands};
use crate::weapons::impacts::{ImpactFile, Impacts};
use crate::weapons::skins::Skin;
use crate::weapons::stats::{WeaponStats, find_weapon, first_weapons, use_own_weapons};
use crate::weapons::weapon::{Clock, Weapon};
use combat::Fight;
use editor::DrillEditor;
use input::{Capture, Input};
use jobs::{Job, Later};
use loading::Opening;
use loadout::{Born, Request};
use menu::showcase::Showcase;
use menu::skin_pictures::SkinPictures;
use menu::{Carried, Menus, Next};
use sound::Sound;
use spike_play::Defuse;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use wgpu::{Device, Queue, TextureFormat, TextureView};

/// Its data file and its line in the loadout.
pub const KNIFE: &str = "Knife";

pub(super) fn slot_of(weapon: &str) -> usize {
    usize::from(find_weapon(weapon).is_some_and(|i| i.category == "Sidearms"))
}

/// False for a file of another version.
fn is_current(file: &Path, version: &[u8; 4]) -> bool {
    let mut m = [0; 4];
    let read = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut m));
    read.is_ok() && m == *version || crate::make::can_make(file)
}

/// What to open, and with what.
#[derive(Clone)]
pub struct Options {
    /// The folder of the reader of the installed game, or any folder inside of it.
    pub home: PathBuf,
    /// What was read from the installed game. Empty: no weapons.
    pub data: PathBuf,
    /// The weapons in it are those that Railshot makes itself.
    pub own_weapons: bool,
    /// A .map file, or a built-in room by its name.
    pub map: PathBuf,
    /// So many bots on an open map, from the start.
    pub bots: u32,
    /// Shown small in a corner.
    pub version: String,
    /// Instead of those of the last time.
    pub weapon: String,
    pub agent: String,
    /// The same dice every time.
    pub seed: Option<u32>,
    /// Nothing is left to other threads: every run is the same.
    pub waits: bool,
    /// What time it is for the weapons, in tests.
    pub clock: Option<Clock>,
    /// The loadout and the chat are kept in the data folder.
    pub keeps: bool,
    /// Played as soon as the map is open.
    pub drill: Option<PathBuf>,
    /// Each against all, as soon as the map is open. `bots` counts where there is no room for it.
    pub deathmatch: bool,
    /// The font of the interface, and others for the letters it lacks.
    pub font: Arc<[u8]>,
    pub symbols: Vec<Arc<[u8]>>,
    /// The letters standing in the rooms.
    pub bold: Arc<[u8]>,
    /// The heavy letters of the numbers in the rhythm room. Empty: those of the interface.
    pub numbers: Arc<[u8]>,
}

/// Which windows are open over the game.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ui {
    pub menu_open: bool,
    pub shop_open: bool,
    pub focused: bool,
    pub capture: Option<Capture>,
}

/// What could not be used, and why.
#[derive(Clone, Debug, Default)]
pub struct Errors {
    pub map: String,
    pub weapon: String,
    pub bots: String,
    pub impacts: String,
    pub spike: String,
    pub abilities: String,
    pub banner: String,
    pub hud: String,
}

/// What is read from the installed game, each once.
struct Reads {
    skin: Job,
    knife: Job,
    hands: Job,
    agents: Job,
    impacts: Job,
    surfaces: Job,
    voices: Job,
    banners: Job,
    stats: Job,
    hud: Job,
    sky: Job,
    spike: Job,
    abilities: Job,
}

/// Seconds, and what the corner of the screen says about them.
#[derive(Default)]
struct Times {
    start: f64,
    /// Of the first frame.
    first: Option<f64>,
    /// Of the last frame, however long.
    gap: f64,
    told_at: f64,
    durations: Vec<f32>,
    average_fps: f32,
    worst_fps: f32,
    /// Milliseconds of the rules and of the drawing: the sum, and the average of the last half second.
    sum: (f64, f64),
    cost: (f64, f64),
}

pub struct App {
    options: Options,
    pub settings: Settings,
    pub ui: Ui,
    pub errors: Errors,
    v: Renderer,
    painting: Arc<Painting>,
    reads: Reads,

    level: Level,
    mode: GameMode,
    scene: Option<Scene>,
    sign: Option<Sign>,
    glass: Option<Glass>,
    parts: MapParts,
    parts_drawn: Vec<PartState>,
    part_sounds: map_parts::Heard,
    /// Those that sound and may go on, each with its part, which who hears them walks by.
    parts_heard: Vec<(usize, usize)>,
    ambience: Ambience,
    passages: passages::Passages,
    ways: Option<Arc<Ways>>,
    ways_loading: Later<Ways>,
    seen: radar::Seen,

    fight: Fight,
    style: Option<HudStyle>,
    /// Without a window and sound.
    alone: bool,
    host: Box<dyn Host>,
    skeleton: Option<Arc<BotSkeleton>>,
    /// Instead of the drill, while it is being made.
    editor: Option<Box<DrillEditor>>,
    editor_key: bool,
    drill_title: String,
    /// Of the deathmatch.
    moment: deathmatch::Moment,
    /// Places to come back at in a free game on a map of our own. Looked up once.
    shelters: Vec<crate::deathmatch::FreeStart>,
    /// The next frames go on without a picture, which nobody would see.
    pub blind: bool,
    /// Where one starts in the map without a drill.
    drill_home: Option<(Player, f32)>,
    /// The last one seen.
    drill_streak: i32,
    round_ended: bool,

    sound: Sound,
    player_of_sounds: Option<Rc<RefCell<mixer::Player>>>,
    has_sound: bool,

    has_weapons: bool,
    weapon: Weapon,
    /// A weapon of its own, always loaded, to draw instantly.
    knife: Weapon,
    knife_eye: Vec3,
    knife_dir: Vec3,
    skins: BTreeMap<String, Vec<Skin>>,
    born: BTreeMap<String, Born>,
    skin_in_use: BTreeMap<String, String>,
    request: Request,
    wanted_weapon: String,
    /// What the window of the weapons says.
    pub notice: String,
    /// What only the window knows: how long the graphics card draws, in milliseconds, and the memory in use, in MB. 0: it does not say.
    pub gpu_ms: f64,
    pub memory_mb: f32,
    /// Primary and secondary.
    loadout: [String; 2],
    /// 0 primary, 1 secondary, 2 knife.
    hand: usize,
    previous_hand: usize,
    last_hand: usize,
    /// What was in the hand when the ability took its place.
    ability_hand: usize,
    stats: BTreeMap<String, WeaponStats>,
    agents: Vec<Agent>,
    agents_used: Vec<i32>,
    /// By the name of its file.
    agent: String,
    agent_loading: String,
    hands_loading: Later<Result<Arc<Hands>, String>>,
    reading_skull: bool,
    list_rebuilt: bool,

    spike_view: Option<SpikeView>,
    spike_loading: Later<Result<SpikeLook, String>>,
    defuse: Defuse,

    /// Of the agent in use; None: it has none yet.
    abilities: Option<Box<dyn AbilityKit>>,
    ability_view: Option<AbilityView>,
    /// Of the abilities that aren't the game's.
    own_view: Option<OwnView>,
    ability_loading: Later<Result<AbilityLook, String>>,
    ability_clicks: AbilityInput,
    abilities_of: String,
    /// The hands.
    ability_took: bool,

    footsteps: Footsteps,
    /// Of the last ground stepped on.
    ground_surface: i32,
    narration: Narration,
    narrated: bool,
    told_win: bool,
    voices_asked: bool,
    /// The round that is about to begin has no line yet.
    waits_to_start: bool,

    fonts: Rc<Fonts>,
    hud: Option<GameHud>,
    painter: Painter,
    symbols: Vec<Arc<[u8]>>,
    countdown: Countdown,
    menus: Menus,
    /// Of the menus: the click that opens a place may go on while it opens.
    menu_sound: Sound,
    /// What they played in this frame.
    pub cues: Vec<HudSound>,
    /// How much larger than usual the person has things on the screen.
    pub dpi: f32,
    /// What goes on in the next place, and where that is. None: nowhere yet.
    pub carried: Carried,
    pub next: Option<Next>,
    /// The player wants to leave this place.
    pub quit: bool,
    chat: chat::Chat,
    /// What is in the three places, until something of it changes.
    inventory: Option<[Item; 3]>,
    /// What is still missing of the place, and the picture over it.
    opening: Opening,

    pub movement: MovementSettings,
    player: Player,
    previous_player: Player,
    /// The player now, between two steps: what the camera follows.
    shown: Player,
    yaw: f32,
    pitch: f32,
    camera: Camera,
    life: f32,
    /// Decided once per frame, before the bots shoot.
    alive: bool,
    deaths: i32,
    died_at: f64,
    /// Seconds played since the match began.
    match_time: f64,
    /// The same, when this life of the player began.
    stood_at: f64,
    trigger_released: bool,
    jump_requested: bool,
    keys: input::Hands,
    crouches: Toggle,
    walks: Toggle,
    /// Walking, not running.
    slowly: bool,
    /// With an ability in them: the share of the speed of how the player moves.
    hands_pace: f32,
    sun_visible: f32,
    sun_target: f32,
    /// Where the player was when the sun was last looked for.
    sun_from: Vec3,

    dice: Random,
    clock: Times,
    time: f64,
    /// Time still to simulate.
    step_time: f64,
    dt: f32,
}

impl App {
    /// `speaker`: of `audio::mixer`; None: without sound. `now`: seconds, the same clock as in `frame`.
    pub fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        (w, h): (u32, u32),
        options: Options,
        settings: Settings,
        speaker: Option<mixer::Player>,
        now: f64,
    ) -> Self {
        use_own_weapons(options.own_weapons);
        let player_of_sounds = speaker.map(|p| Rc::new(RefCell::new(p)));
        let sound = match &player_of_sounds {
            Some(p) => Sound::new(p.clone()),
            None => Sound::silent(),
        };
        let mut app = Self::with_sound(
            device,
            queue,
            format,
            (w, h),
            options,
            settings,
            sound,
            player_of_sounds.is_some(),
            now,
        );
        app.player_of_sounds = player_of_sounds;
        app
    }

    pub fn with_sound(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        (w, h): (u32, u32),
        options: Options,
        settings: Settings,
        sound: Sound,
        has_sound: bool,
        now: f64,
    ) -> Self {
        let mut v = Renderer::new(device, queue, format, w, h);
        let painting = Painting::new(&v);
        let data = options.data.clone();
        let job = |log: &str| Job::new(&options.home, &data, log);
        let reads = Reads {
            skin: job("reader.log"),
            knife: job("knife.log"),
            hands: job("hands.log"),
            agents: job("agents.log"),
            impacts: job("impacts.log"),
            surfaces: job("surfaces.log"),
            voices: job("voices.log"),
            banners: job("banners.log"),
            stats: job("stats.log"),
            hud: job("hud.log"),
            sky: job("sky.log"),
            spike: job("spike.log"),
            abilities: job("abilities.log"),
        };
        let mut dice = match options.seed {
            Some(s) => Random::new(s),
            None => Random::new(
                std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), 0) as u32,
            ),
        };
        let weapon = || match &options.clock {
            Some(c) => Weapon::with_clock(&painting, c.clone()),
            None => Weapon::new(&painting),
        };
        let fonts = Rc::new(Fonts::new());
        let mut main = vec![options.font.clone()];
        main.extend_from_slice(&options.symbols);
        let text = fonts.add(&main);
        let hud = text.map(|f| GameHud::new(HudArt::new(fonts.clone(), f)));
        let style = text.map(|text| HudStyle {
            fonts: fonts.clone(),
            text,
            number: fonts
                .add(std::slice::from_ref(&options.numbers))
                .unwrap_or(text),
        });
        let mut fight = Fight {
            bots: Bots::default(),
            look: None,
            drill: None,
            impacts: Impacts::new(&mut v, &painting),
            surfaces: SurfaceSounds::default(),
            score: Scoreboard::default(),
            banner: None,
            narrator: Narrator::new(data.join("voices")),
            sound: sound.clone(),
            has_sound,
            weapon: String::new(),
            skin: String::new(),
            active: false,
            blood: true,
            alpha: 1.0,
            time: now,
            victim: None,
            rhythm: None,
            interval: 1.0,
            done: Vec::new(),
        };
        if let Some(s) = options.seed {
            fight.impacts.dice = Random::new(s);
        }
        let level = Level::new(&options.map);
        let pictures = SkinPictures::new(device, queue, data.join("icons"));
        let menus = Menus::new(pictures, Showcase::new(weapon()));
        let mut app = Self {
            weapon: weapon(),
            knife: weapon(),
            painter: Painter::new(&mut v),
            symbols: options.symbols.clone(),
            has_weapons: !data.as_os_str().is_empty() && data.is_dir(),
            narration: Narration::new(options.seed.unwrap_or_else(|| dice.bits())),
            mode: GameMode::of(&level),
            level,
            settings,
            ui: Ui {
                focused: true,
                ..Ui::default()
            },
            errors: Errors::default(),
            v,
            painting,
            reads,
            scene: None,
            sign: None,
            glass: None,
            parts: MapParts::default(),
            parts_drawn: Vec::new(),
            part_sounds: Vec::new(),
            parts_heard: Vec::new(),
            ambience: Ambience::new(4),
            passages: Default::default(),
            ways: None,
            ways_loading: Later::default(),
            seen: Default::default(),
            fight,
            style,
            alone: options.waits,
            host: Box::new(()),
            skeleton: None,
            editor: None,
            editor_key: false,
            drill_title: String::new(),
            moment: deathmatch::Moment::default(),
            shelters: Vec::new(),
            blind: false,
            drill_home: None,
            drill_streak: 0,
            round_ended: false,
            sound: sound.clone(),
            player_of_sounds: None,
            has_sound,
            knife_eye: Vec3::default(),
            knife_dir: Vec3::default(),
            skins: BTreeMap::new(),
            born: BTreeMap::new(),
            skin_in_use: BTreeMap::new(),
            request: Request::default(),
            wanted_weapon: first_weapons()[0].into(),
            notice: String::new(),
            gpu_ms: 0.0,
            memory_mb: 0.0,
            loadout: first_weapons().map(Into::into),
            hand: 0,
            previous_hand: 0,
            last_hand: 1,
            ability_hand: 0,
            stats: BTreeMap::new(),
            agents: Vec::new(),
            agents_used: Vec::new(),
            // the name Jett has in the files
            agent: if options.own_weapons {
                "trooper"
            } else {
                "Wushu"
            }
            .into(),
            agent_loading: String::new(),
            hands_loading: Later::default(),
            reading_skull: false,
            list_rebuilt: false,
            spike_view: None,
            spike_loading: Later::default(),
            defuse: Defuse::default(),
            abilities: None,
            ability_view: None,
            own_view: None,
            ability_loading: Later::default(),
            ability_clicks: AbilityInput::default(),
            abilities_of: String::new(),
            ability_took: false,
            footsteps: Footsteps::default(),
            ground_surface: 1,
            narrated: false,
            told_win: false,
            voices_asked: false,
            waits_to_start: true,
            fonts,
            hud,
            countdown: Countdown::default(),
            menus,
            menu_sound: sound,
            cues: Vec::new(),
            dpi: 1.0,
            carried: Carried::new(&options.home, &data),
            next: None,
            quit: false,
            chat: chat::Chat::default(),
            inventory: None,
            opening: Opening::default(),
            movement: MovementSettings::default(),
            player: Player::default(),
            previous_player: Player::default(),
            shown: Player::default(),
            yaw: 0.0,
            pitch: 0.0,
            camera: Camera::default(),
            life: FULL_LIFE,
            alive: true,
            deaths: 0,
            died_at: 0.0,
            match_time: 0.0,
            stood_at: 0.0,
            trigger_released: true,
            jump_requested: false,
            keys: input::Hands::default(),
            crouches: Toggle::default(),
            walks: Toggle::default(),
            slowly: false,
            hands_pace: 0.0,
            sun_visible: 1.0,
            sun_target: 1.0,
            sun_from: vec3(1e9, 0.0, 0.0),
            dice,
            clock: Times::default(),
            time: now,
            step_time: 0.0,
            dt: 0.0,
            options,
        };
        app.start_opening();
        if app.options.waits {
            app.finish_opening(now);
        }
        app
    }

    fn load_level(&mut self, read: Result<(), String>) {
        let sky = self.level.sky_color.unwrap_or(vec3(0.45, 0.6, 0.78));
        self.v.sky = [sky.x.into(), sky.y.into(), sky.z.into(), 1.0];
        if let Some(s) = &self.level.sign
            && let Some(l) = Letters::of_windows(&s.text, &self.options.bold)
        {
            self.sign = Sign::new(&mut self.v, &l, s.center, s.width, s.relief);
        }
        if !self.level.glass.is_empty() {
            self.glass = Some(Glass::new(&mut self.v, self.level.glass.clone()));
        }
        if self.level.is_backdrop {
            return self.show_backdrop(read, true);
        }
        let scene = match (read, &self.level.map) {
            (Ok(()), Some(m)) => Scene::new(&mut self.v, m, &self.level.air).map(Some),
            (Ok(()), None) => Ok(None),
            (Err(e), _) => Err(e),
        };
        match scene {
            Ok(s) => self.scene = s,
            Err(e) => {
                self.errors.map = e;
                self.level.map = None;
            }
        }
        if self.level.map.is_some() {
            self.level.start_from_map();
            if let Some(m) = &mut self.level.map {
                self.passages = passages::Passages::of(m);
                m.collision.ropes = Arc::new(std::mem::take(&mut m.ropes));
            }
            self.fight.bots.uses = Some(MapUse::new(self.passages.portals.all.clone()));
            self.find_ways();
            if let Some(file) = &self.level.file {
                self.ambience.open(file.with_extension("amb"));
            }
        }
        self.drop_drawn_map();
        let Some(m) = &mut self.level.map else { return };
        let sounds = std::mem::take(&mut m.part_sounds).into_iter();
        self.part_sounds = sounds.map(|s| (Arc::new(s.event), s.curves)).collect();
        let parts = Arc::new(std::mem::take(&mut m.parts));
        self.parts = MapParts::new(parts, self.level.world_mut());
        self.place_parts();
    }

    /// Walking the whole map takes a moment: it goes on behind, over a copy, since the pieces of the map move meanwhile. In it every door is
    /// open and nothing that breaks is there: who gets to one opens it or breaks it (`MapUse`).
    fn find_ways(&mut self) {
        let (mut world, start) = (self.level.world().clone(), self.level.start.pos);
        for (k, p) in self
            .level
            .map
            .iter()
            .flat_map(|m| m.parts.iter().enumerate())
        {
            let still = length(p.opens) <= 0.0;
            world.move_part(
                k as i32,
                p.opens,
                p.turns != 0.0 || (still && p.life > 0.0),
                0.0,
            );
        }
        let portals = self.passages.portals.all.clone();
        self.ways_loading = Later::new(move || {
            let mut r = Ways::default();
            r.find_with(&world, &[start], &portals);
            r
        });
    }

    /// What the scene already has does not stay in memory twice.
    fn drop_drawn_map(&mut self) {
        if let Some(m) = &mut self.level.map {
            m.textures = Vec::new();
            m.meshes = Vec::new();
            m.pieces = Vec::new();
            m.programs = Vec::new();
            m.painted = Vec::new();
        }
    }

    /// The place works without its sky, which is read from the game in the background the first time. `asks`: that it was not yet.
    fn open_backdrop(&mut self) {
        let read = self.level.load_file();
        self.show_backdrop(read, false);
    }

    fn show_backdrop(&mut self, read: Result<(), String>, asks: bool) {
        self.scene = match (read, &self.level.map) {
            (Ok(()), Some(m)) => Scene::new(&mut self.v, m, &self.level.air).ok(),
            _ => None,
        };
        if self.scene.is_none() {
            self.level.map = None;
            if asks && let Some(f) = &self.level.file {
                self.reads.sky.start(&["sky", &f.to_string_lossy()]);
            }
        }
        self.drop_drawn_map();
    }

    /// Where new dice start.
    fn chance(&mut self) -> u32 {
        self.options.seed.unwrap_or_else(|| self.dice.bits())
    }

    pub fn playing(&self) -> bool {
        !self.ui.menu_open && self.ui.focused
    }

    /// Seconds since the match opened.
    fn elapsed(&self) -> f64 {
        self.time - self.clock.start
    }

    /// For what moves by itself. Counted from the first frame, so that it stays fine after days.
    fn seconds_drawn(&self) -> f32 {
        (self.time - self.clock.first.unwrap_or(self.time)) as f32
    }

    /// Of the window.
    pub fn resize(&mut self, w: u32, h: u32) {
        self.v.resize(w, h);
    }

    /// The resolution chosen in the menu, between two frames.
    fn show_screen(&mut self) {
        let s = &self.settings;
        let (mut w, mut h) = (s.resolution_width as u32, s.resolution_height as u32);
        let window = self.v.window_size();
        // chosen on a larger monitor
        if w as f32 > window.0 || h as f32 > window.1 {
            (w, h) = (0, 0);
        }
        (self.v).show(w, h, s.render_scale / 100.0, s.true_stretch > 0.0);
    }

    fn advance_clock(&mut self, now: f64) {
        let c = &mut self.clock;
        c.first.get_or_insert(now);
        c.gap = now - self.time;
        self.time = now;
        self.dt = c.gap.clamp(0.0, 0.1) as f32;
        c.durations.push(self.dt);
        if now - c.told_at < 0.5 {
            return;
        }
        let n = c.durations.len();
        let sum: f32 = c.durations.iter().sum();
        c.durations.sort_by(f32::total_cmp);
        c.average_fps = n as f32 / sum.max(1e-9);
        c.worst_fps = 1.0 / c.durations[(n as f64 * 0.99) as usize].max(1e-9);
        c.cost = (c.sum.0 / n as f64, c.sum.1 / n as f64);
        c.sum = (0.0, 0.0);
        c.durations.clear();
        c.told_at = now;
    }

    /// One frame: what happened until `now`, and its picture in `window`, which must be allowed to be copied from.
    pub fn frame(&mut self, window: &TextureView, input: &Input, now: f64) {
        if self.opening.is_going() {
            return self.draw_loading(window, now);
        }
        let begun = std::time::Instant::now();
        self.cues.clear();
        self.read_window(input);
        self.show_screen();
        self.advance_clock(now);
        if let Some(w) = self.ways_loading.take(self.options.waits) {
            self.take_ways(w);
        }
        self.poll_chart();
        self.poll_readers();
        self.poll_spike();
        self.poll_abilities();
        self.poll_weapons();
        // in a drill, the end of the round is what brings the player back
        let back = match &self.fight.drill {
            Some(d) => d.over() && d.deathmatch().is_none(),
            None => self.life <= 0.0 && self.time - self.died_at > RESPAWN_DELAY,
        };
        if self.playing() && back {
            self.respawn();
        } else if self.playing() {
            self.turn_deathmatch();
        }
        self.alive = self.life > 0.0;
        // The menus change what is open during the frame; the decisions of this frame use what was open at its start.
        let playing = self.playing();
        self.read_keys(input);
        self.drill_keys();
        self.rhythm_frame(playing && !self.ui.shop_open);
        if self.fight.drill.is_some() {
            if playing {
                if self.keys.clicked[Action::Restart] {
                    self.restart_drill();
                }
                self.round_sounds();
                let wait = self.fight.drill.as_ref().map_or(0.0, |d| d.wait());
                self.countdown.update(&mut self.sound, f64::from(wait));
            } else {
                self.countdown.reset();
            }
        }
        if playing && self.editor.is_none() && !self.fight.waits() {
            self.match_time += f64::from(self.dt);
        }
        self.fight.weapon.replace_range(.., self.weapon.name());
        self.fight.skin = self.weapon.skin_color();
        self.fight.interval = 1.0 / f64::from(self.weapon.num().shot.fire_rate.max(0.1));
        // the game goes on behind the buy menu, as in a round of the game, and the player walks with it open
        if self.editor.is_some() {
            self.editor_frame(playing);
        } else if playing {
            self.simulate();
        } else {
            self.jump_requested = false;
        }
        self.place_camera();
        if playing && self.editor.is_none() {
            self.update_weapons();
        } else {
            self.trigger_released = false; // the click on "Resume" does not become a shot
        }
        let runs = playing && self.fight.drill.is_some() && !self.fight.waits();
        self.see_spike(runs);
        self.rhythm_kills();
        self.step_deathmatch();
        self.drill_kills();
        if playing && (self.fight.drill.is_some() || !self.ui.shop_open) {
            self.narrate();
        }
        self.update_chat();
        self.follow_parts();
        self.hear_map(playing);
        if let Some(p) = &self.player_of_sounds {
            p.borrow_mut().update(self.settings.volume);
        }
        self.menu_sounds();

        if let Some(h) = &mut self.hud {
            h.art.list.clear();
        }
        self.fonts.begin();
        if !self.level.is_menu && !self.ui.menu_open {
            self.draw_hud();
        }
        if !self.chat_shows() && !self.ui.menu_open {
            self.draw_reading();
        }
        self.draw_menus(input);
        if let Some(r) = &mut self.fight.rhythm {
            r.build_canvas();
        }
        self.clock.sum.0 += begun.elapsed().as_secs_f64() * 1000.0;
        if self.blind {
            return;
        }
        let begun = std::time::Instant::now();
        self.render_world(window, playing);
        if let Some(h) = &self.hud {
            let mut lists = vec![&h.art.list];
            if let Some(k) = &self.menus.kit {
                lists.extend(k.lists());
            }
            let cover = self.opening.leave(h, self.dt);
            lists.extend(cover.as_ref().map(|c| &c.list));
            (self.painter).draw(&mut self.v, window, &self.fonts, &lists);
        }
        self.v.end(window);
        self.clock.sum.1 += begun.elapsed().as_secs_f64() * 1000.0;
    }

    fn hear_map(&mut self, playing: bool) {
        let on = self.has_sound && self.level.map.is_some() && !self.level.is_backdrop;
        let on = on && !self.level.is_menu && self.editor.is_none() && playing;
        let (eye, yaw) = (self.camera.eye, self.yaw);
        let side = |at| combat::side(yaw, at, eye);
        (self.ambience).update(&mut self.sound, on, eye, side, self.time, self.dt);
    }

    /// Before the program closes.
    pub fn close(&mut self) {
        self.chat_match();
        self.sound.mute_all();
    }
}

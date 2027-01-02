//! Ties everything together: the window, input, playing, editing and requests from AI tools.

use crate::cutscene::{Overlay, Preview};
use crate::Args;
use crate::assets::Reading;
use crate::audio::Audio;
use crate::world::{How, PLAYER, Sound};
use crate::controls::Controls;
use crate::doc::{self, Doc};
use crate::editor::builder::Mods;
use crate::editor::{Action, Editor, Facts, Next};
use crate::graphics;
use crate::pad::{Held, Pad};
use crate::pc::{self, Load, Pace};
use crate::perf::{Perf, Stats};
use crate::play::{Before, Game, Play};
use crate::save::{Place, Session, Snapshot, Store, Way, Wish};
use crate::player::Input;
use crate::remote::{self, Link, Reply, Request};
use crate::discord::{self, Discord};
use crate::reflex::Reflex;
use crate::render::{self, Card, Quality, Upscale, Renderer, View};
use railshot_front::home::{Desk, Home, Want};
use railshot_front::{look as front, window as frame};
use crate::runs::{self, Measuring, Run, Turn};
use crate::scene::PlayerKind;
use crate::editor::export::{self, Ship};
use crate::ship::face::Face;
use crate::shooter::{self, Shooter};
use crate::ship::{self, Project};
use crate::script;
use crate::tray;
use base64::Engine as _;
use egui::{Align2, Color32, FontId, pos2};
use glam::{Quat, Vec2, Vec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

/// The editor doesn't need thousands of frames. This leaves the graphics card cool.
const EDITOR_FPS: f32 = 165.0;
/// While only the interface can be shown, because the rest is still being made.
const WAITING_FPS: f32 = 60.0;
const BACKGROUND_FPS: f32 = 60.0;
/// Without a window only physics runs, and nothing at all is drawn until a picture is asked for.
const HIDDEN_PLAY_FPS: f32 = 60.0;
const HIDDEN_EDIT_FPS: f32 = 5.0;
const HUD_EVERY: Duration = Duration::from_millis(200);
const LOOK: f32 = 0.0011;
const BENCH_FOV: f32 = 72.0;
/// Moving things are drawn in a new place at most this often, which is more than any screen shows.
const FOLLOW_EVERY: Duration = Duration::from_micros(1500);
const LOOK_FOR_NEW_SCRIPTS: Duration = Duration::from_millis(500);
/// How often the size of the place around the player is looked at, for its echo.
const LISTEN_AROUND: Duration = Duration::from_millis(400);
/// Time for the graphics card to reach full speed before a benchmark counts.
const WARM_UP: f32 = 1.5;
/// Without a window, the graphics card is given back when no picture was wanted for this long. It is ready again in a second.
const KEEP_CARD: Duration = Duration::from_secs(60);
const KEEP_CARD_IN_USE: Duration = Duration::from_secs(10);
/// An AI tool that has not asked for anything for this long has forgotten its engine.
const FORGOTTEN: Duration = Duration::from_secs(30 * 60);
/// How long an AI tool waits for a measurement to begin, and the command line.
const LONGEST_QUEUE: Duration = Duration::from_secs(180);
const LONGEST_QUEUE_ALONE: Duration = Duration::from_secs(900);
/// How long a picture may have to wait for a measurement of another test.
const LONGEST_PICTURE: Duration = Duration::from_secs(150);
/// The live view of the tray window.
const GLANCE_WIDTH: u32 = 480;

/// What can wake the engine besides the window itself.
#[derive(Debug)]
pub enum Wake {
    Request(Request),
    /// The interface wants to be painted again after this time.
    Paint(Duration),
}

pub fn run(mut args: Args) -> Result<(), String> {
    if args.player.is_some() {
        // A game for players tells no one about itself, and nothing can steer it from outside.
        let doc = Doc::open(&args.root, args.scene.as_deref())?;
        let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
        let mut app = App { proxy: events.create_proxy(), name: "game".into(), run: None, args, doc: Some(doc), link: None, engine: None, error: None };
        events.run_app(&mut app).map_err(|e| e.to_string())?;
        return app.error.map_or(Ok(()), Err);
    }
    let _only = if args.program {
        // The one before may still be closing.
        let lock = (0..30).find_map(|_| railshot_front::pc::only_one().or_else(|| {
            std::thread::sleep(Duration::from_millis(100));
            None
        }));
        if lock.is_none() {
            frame::to_front("Railshot");
            return Ok(());
        }
        // AI tools use engines of their own, so they never change what the person is working on.
        args.test.get_or_insert_with(|| "window".into());
        lock
    } else {
        None
    };
    if args.films {
        // One is enough for a project, and it looks for more when it is done.
        args.test = Some("clips".into());
        if remote::claim(&args.root, Some("clips")).is_err() {
            return Ok(());
        }
    } else if args.bench.is_none() && !crate::clips::waiting(&args.root).is_empty() {
        // Left over from when the person was busy, or the PC was turned off.
        crate::clips::call(&args.root);
    }
    let (name, _claim) = match args.bench {
        Some(_) => ("benchmark".into(), None),
        None => remote::claim(&args.root, args.test.as_deref()).map(|(n, l)| (n, Some(l)))?,
    };
    let about = runs::Entry {
        name: name.clone(), about: std::mem::take(&mut args.about), by: std::mem::take(&mut args.by), root: args.root.clone(),
        background: args.background, open: !args.background, measures: args.bench.is_some(), films: args.films, ..Default::default()
    };
    // Without the list the engine still works, only not together with others.
    let mut run = Run::join(about).map_err(|e| eprintln!("this engine is not in the list of all: {e}")).ok();
    if args.background {
        pc::set_pace(Pace::Behind);
        tray::call();
        if let (Some(r), None, false) = (&mut run, args.bench, args.films) {
            r.wait_for_room()?;
        }
    }
    if args.films {
        // Before anything is loaded, so that waiting costs the PC nothing.
        if !crate::clips::wait(&args.root, || run.as_ref().is_some_and(Run::told_to_stop)) {
            return Ok(());
        }
        args.size = crate::clips::SIZE;
        (args.edit, args.mute) = (true, true);
        args.scene = crate::clips::next(&args.root).map(|(_, o)| o.scene).filter(|s| args.root.join("scenes").join(format!("{s}.json")).is_file());
    }
    let mut doc = Doc::open(&args.root, args.scene.as_deref())?;
    if let Some(game) = &args.game {
        doc.start_game(game, args.style.as_deref(), None, None)?;
    }
    let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
    let link = match args.bench {
        Some(_) => None,
        None => Some(remote::listen(&args.root, &name, args.owner.as_deref(), events.create_proxy())?),
    };
    if let (Some(r), Some(l)) = (&mut run, &link) {
        r.change(|e| (e.port, e.token) = (Some(l.port), l.token.clone()));
    }
    let mut app = App { proxy: events.create_proxy(), name, run, args, doc: Some(doc), link, engine: None, error: None };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

/// Ask the person for a model, or for a folder with one.
#[cfg(windows)]
fn choose(window: &Window, folder: bool) -> Option<std::path::PathBuf> {
    let ask = rfd::FileDialog::new().set_parent(window);
    if folder {
        ask.set_title("A folder with a model or with pictures").pick_folder()
    } else {
        ask.set_title("Import a model").add_filter("Models", &["glb", "gltf", "fbx", "obj", "stl", "json"]).pick_file()
    }
}
#[cfg(windows)]
fn choose_picture(window: &Window) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_parent(window).set_title("The icon of your game").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "ico", "bmp"]).pick_file()
}
#[cfg(windows)]
fn choose_sky(window: &Window) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_parent(window).set_title("A picture of a whole sky").add_filter("Panoramas", &["hdr", "png", "jpg", "jpeg"]).pick_file()
}
#[cfg(not(windows))]
fn choose_sky(_: &Window) -> Option<std::path::PathBuf> {
    None
}
#[cfg(not(windows))]
fn choose_picture(_: &Window) -> Option<std::path::PathBuf> {
    None
}
#[cfg(not(windows))]
fn choose(_: &Window, _: bool) -> Option<std::path::PathBuf> {
    None
}

#[cfg(windows)]
fn choose_place(window: &Window) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_parent(window).set_title("A place or model from Roblox").add_filter("Roblox files", &["rbxl", "rbxlx", "rbxm", "rbxmx"]).pick_file()
}
#[cfg(not(windows))]
fn choose_place(_: &Window) -> Option<std::path::PathBuf> {
    None
}
#[cfg(windows)]
fn choose_motion(window: &Window) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_parent(window).set_title("A recorded movement").add_filter("Movements", &["bvh", "fbx", "glb", "gltf", "json"]).pick_file()
}
#[cfg(not(windows))]
fn choose_motion(_: &Window) -> Option<std::path::PathBuf> {
    None
}
fn is_motion(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bvh"))
}
#[cfg(windows)]
fn choose_unreal(window: &Window) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_parent(window).set_title("Your game made with Unreal Engine").add_filter("Games and projects", &["exe", "uproject"]).pick_file()
}
#[cfg(not(windows))]
fn choose_unreal(_: &Window) -> Option<std::path::PathBuf> {
    None
}
fn is_unreal(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("uproject"))
}
fn is_place(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["rbxl", "rbxlx", "rbxm", "rbxmx"].iter().any(|r| e.eq_ignore_ascii_case(r)))
}

struct App {
    proxy: EventLoopProxy<Wake>,
    name: String,
    run: Option<Run>,
    args: Args,
    doc: Option<Doc>,
    #[expect(dead_code, reason = "removes its file when the engine closes")]
    link: Option<Link>,
    engine: Option<Engine>,
    error: Option<String>,
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Some(doc) = self.doc.take() else { return };
        match Engine::new(el, &self.args, doc, std::mem::take(&mut self.name), self.run.take(), self.proxy.clone()) {
            Ok(e) => self.engine = Some(e),
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(e) = &mut self.engine {
            e.window_event(el, event);
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (Some(e), DeviceEvent::MouseMotion { delta }) = (&mut self.engine, event) {
            e.mouse(delta.0 as f32, delta.1 as f32);
        }
    }
    fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
        match (&mut self.engine, wake) {
            (Some(e), Wake::Request(r)) => e.request(el, r),
            (Some(e), Wake::Paint(delay)) => e.paint_at = e.paint_at.min(Instant::now() + delay.min(Duration::from_secs(3600))),
            (None, Wake::Paint(_)) => {}
            (None, Wake::Request(r)) => drop(r.reply.send(Err("the engine is still starting".into()))),
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(e) = &mut self.engine else { return };
        if e.films {
            e.film_clips(el);
            return el.exit();
        }
        if let Some(until) = e.wait_until() {
            el.set_control_flow(ControlFlow::WaitUntil(until));
            return;
        }
        el.set_control_flow(ControlFlow::Poll);
        if let Err(problem) = e.frame(false, el) {
            self.error = Some(problem);
            el.exit();
        }
        if e.quit {
            el.exit();
        }
    }
}

struct Bench {
    seconds: f32,
    age: f32,
    perf: Perf,
    was_playing: bool,
    /// The way back to an AI tool, or nothing when started from the command line.
    reply: Option<Reply>,
    #[expect(dead_code, reason = "all other engines rest until this is dropped")]
    alone: Measuring,
}

/// A benchmark that waits until nothing else would spoil it.
struct Queue {
    seconds: f32,
    since: Instant,
    line: Measuring,
    reply: Option<Reply>,
}

/// A walk that an AI tool has asked for.
struct Walk {
    input: Input,
    left: f32,
    /// Keys to hold down meanwhile, by the names scripts use.
    keys: Vec<String>,
    reply: Reply,
}

mod clips;
mod menus;
mod shooting;

struct Engine {
    /// The name of this test.
    name: String,
    run: Option<Run>,
    /// Started in the background. Closing the window then only hides it.
    background: bool,
    /// The person needs the PC for something else.
    in_use: bool,
    /// Another test measures speed, so this one stands still.
    paused: bool,
    last_look: Instant,
    last_call: Instant,
    last_asked: Instant,
    last_drawn: Instant,
    /// What AI tools have asked for, for the person to read.
    recent: VecDeque<(Instant, String)>,
    /// The turn of the last picture. It is kept for a while when the person needs the PC, to leave gaps.
    rest: Option<(Turn, Instant)>,
    queue: Option<Queue>,
    hidden: bool,
    mute: bool,
    window: Arc<Window>,
    /// Without a window it is only there while pictures are wanted, because it needs a lot of graphics memory.
    renderer: Option<Renderer>,
    /// The window's part of it, which can show the interface while another thread makes the rest.
    card: Option<Card>,
    making: Option<JoinHandle<Renderer>>,
    /// A person has pressed play before the renderer was ready.
    play_soon: bool,
    /// Pages without a scene are only painted when something on them changes, at this time.
    paint_at: Instant,
    proxy: EventLoopProxy<Wake>,
    /// For players: there is only the game, and no way to the editor.
    face: Option<Face>,
    /// The program with its home page, and not an engine for one project.
    program: bool,
    /// The window stays unseen until there is something in it.
    shown: bool,
    /// A picture with the editor around it is wanted, though nobody sees the window.
    with_editor: bool,
    options: render::Options,
    ctx: egui::Context,
    egui: egui_winit::State,
    doc: Doc,
    editor: Editor,
    /// Saved games, keys and settings of whoever plays.
    store: Rc<Store>,
    pad: Option<Pad>,
    /// How the gamepad is held, as far as we know.
    held: Held,
    play: Option<Play>,
    audio: Option<Audio>,
    perf: Perf,
    stats: Stats,
    keys: HashSet<KeyCode>,
    /// Where the mouse pointer is in the window, from 0 to 1.
    pointer: Vec2,
    /// A script keeps the mouse in the window.
    confined: bool,
    last_follow: Instant,
    last_script_check: Instant,
    last_listen: Instant,
    captured: bool,
    /// A menu of the running game is open, and has the mouse and the keys.
    in_menu: bool,
    /// For menus: what the gamepad held when they closed, and when a held direction moves on again.
    pad_deaf: HashSet<&'static str>,
    pad_again: Option<(crate::menu::Nav, Instant)>,
    /// What the words for keys in menus were made from.
    keys_known: (u64, bool, crate::controls::Maker),
    focused: bool,
    seen: (u64, u64),
    /// The revision of the scene that bounced light was worked out for. It is slow, and stays the same when playing starts.
    lit: u64,
    started: Instant,
    last_frame: Instant,
    /// The time of the picture while the game stands still between exact steps, for pictures of chosen moments.
    still: Option<f64>,
    last_hud: Option<Instant>,
    playing_since: Instant,
    note: Option<(String, Instant)>,
    bench: Option<Bench>,
    /// A moment of a cutscene that an AI tool wants a picture of.
    film: Option<Preview>,
    /// While pictures of a cutscene are taken, clouds and water are where they are at that moment of it.
    film_time: Option<f32>,
    /// Which moment of a cutscene the picture shows, and what lies over the running game.
    /// The state of the weapon on the stage that is drawn.
    hands_seen: u64,
    film_seen: u64,
    /// How the page for maps showed the scene last: without roofs, and in an even light.
    map_view: (bool, bool),
    /// What lies around by itself.
    strewn: crate::strew::Strewn,
    overlay: Overlay,
    walk: Option<Walk>,
    /// This is the helper that films clips of what has changed, and nothing else.
    films: bool,
    /// The scene as it was before an AI tool saved it last, and its file.
    saved_before: Option<(String, Option<crate::scene::Scene>)>,
    /// Only there while a person plays in the window, and the project has an application id.
    discord: Option<Discord>,
    /// The tactical shooter has the window. Everything else waits behind it.
    shooter: Option<Box<Shooter>>,
    shooter_soon: Option<shooter::Start>,
    /// Our own weapons and bots for it, while they are made.
    shooter_pack: Option<shooter::pack::Work>,
    /// The program was started for it alone, and ends with it.
    shooter_only: bool,
    quit: bool,
}

impl Engine {
    fn new(el: &ActiveEventLoop, args: &Args, doc: Doc, name: String, run: Option<Run>, proxy: EventLoopProxy<Wake>) -> Result<Self, String> {
        let shape = frame::Shape { title: "Railshot", size: railshot_front::home::SIZE, flexible: true };
        let mut attributes = frame::attributes(el, &shape);
        let face = args.player.clone().map(Face::new).transpose()?;
        if let Some(f) = &face {
            attributes = attributes
                .with_title(f.game.project.name.clone())
                .with_decorations(true)
                .with_fullscreen(args.fullscreen.then_some(Fullscreen::Borderless(None)));
        } else if !args.program {
            attributes = attributes
                .with_inner_size(PhysicalSize::new(args.size.0, args.size.1))
                .with_visible(!args.background)
                .with_active(!args.no_focus && !args.background)
                .with_fullscreen((args.fullscreen && !args.background).then_some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(attributes).map_err(|e| e.to_string())?);
        match &face {
            Some(f) => f.dress(&window),
            None => frame::dress(&window),
        }
        let (ctx, egui) = interface_for(&window, &proxy);
        let now = Instant::now();
        let place = args.place.clone().unwrap_or_else(|| Place::editor(&doc.root, args.background.then_some(name.as_str())));
        let usual = Controls::load(&doc.root).unwrap_or_else(|e| {
            eprintln!("{e}");
            Controls::default()
        });
        let store = Rc::new(Store::new(place, usual));
        let mut engine = Self {
            name,
            run,
            background: args.background,
            in_use: false,
            paused: false,
            last_look: now,
            last_call: now,
            last_asked: now,
            last_drawn: now,
            recent: VecDeque::new(),
            rest: None,
            queue: None,
            hidden: args.background,
            mute: args.mute,
            window,
            renderer: None,
            card: None,
            making: None,
            play_soon: false,
            paint_at: now,
            proxy,
            program: args.program,
            shown: !args.program && face.is_none(),
            face,
            with_editor: false,
            options: args.render,
            ctx,
            egui,
            doc,
            editor: Editor::new(),
            store,
            pad: (!args.background && args.bench.is_none()).then(Pad::start),
            held: Held::default(),
            play: None,
            audio: if args.mute || args.background { None } else { Audio::new() },
            perf: Perf::new(2.0),
            stats: Stats::default(),
            keys: HashSet::new(),
            pointer: Vec2::splat(0.5),
            confined: false,
            last_follow: now,
            last_script_check: now,
            last_listen: now,
            captured: false,
            in_menu: false,
            pad_deaf: HashSet::new(),
            pad_again: None,
            keys_known: (u64::MAX, false, Default::default()),
            focused: !args.no_focus && !args.background,
            seen: (0, 0),
            lit: 0,
            started: now,
            last_frame: now,
            still: None,
            last_hud: None,
            playing_since: now,
            note: None,
            bench: None,
            film: None,
            hands_seen: 0,
            film_time: None,
            film_seen: 0,
            map_view: (false, false),
            strewn: Default::default(),
            overlay: Overlay::default(),
            walk: None,
            films: args.films,
            saved_before: None,
            discord: None,
            shooter: None,
            shooter_soon: args.shooter.clone(),
            shooter_pack: None,
            shooter_only: args.shooter.is_some() && !args.program,
            quit: false,
        };
        if engine.face.is_some() {
            engine.recall_settings();
        }
        if !args.background {
            if args.edit && args.bench.is_none() || args.player.is_some() { engine.begin_card()? } else { engine.need_card()? }
        }
        if let Some(seconds) = args.bench {
            engine.queue = Some(Queue { seconds, since: now, line: Measuring::default(), reply: None });
        } else if args.player.is_some() {
            engine.play_soon = true;
            return Ok(engine);
        } else if !args.edit && args.shooter.is_none() {
            engine.play_scene(&Way::default());
        }
        let home = if args.program { Home::new(engine.doc.root.clone())? } else { Home::guest(engine.doc.root.clone()) };
        engine.editor.move_in(home, args.open.or((!args.program).then_some(Desk::Scene)));
        if args.block_pictures {
            engine.editor.take_block_pictures();
        }
        let done = args.import.as_deref().map(|f| engine.editor.bring_in(&mut engine.doc, f));
        engine.note = done.map(|n| (n, now));
        Ok(engine)
    }

    /// Show the interface at once, and get the rest ready meanwhile.
    fn begin_card(&mut self) -> Result<(), String> {
        let card = Card::new(self.window.clone(), self.options)?;
        let base = card.base.clone();
        self.making = Some(std::thread::spawn(move || Renderer::make(base)));
        self.card = Some(card);
        Ok(())
    }
    /// Put the two parts together once the slow one is done, or wait for it.
    fn join_card(&mut self, wait: bool) -> Result<(), String> {
        if !wait && self.making.as_ref().is_none_or(|m| !m.is_finished()) {
            return Ok(());
        }
        if let (Some(m), Some(card)) = (self.making.take(), self.card.take()) {
            let made = m.join().map_err(|_| "the renderer could not be made")?;
            self.renderer = Some(made.join(card));
            (self.seen, self.lit) = ((0, 0), 0);
            self.last_hud = None;
        }
        Ok(())
    }

    /// Get the graphics card ready to draw, if it isn't.
    fn need_card(&mut self) -> Result<(), String> {
        self.last_drawn = Instant::now();
        self.join_card(true)?;
        self.know_detail();
        if self.renderer.is_some() {
            return Ok(());
        }
        let mut r = Renderer::new(self.window.clone(), self.options)?;
        r.set_offscreen(self.hidden);
        self.renderer = Some(r);
        // The interface has to send its letters again, and the scene everything.
        (self.ctx, self.egui) = interface_for(&self.window, &self.proxy);
        self.editor.forget_pictures(&self.doc);
        (self.seen, self.lit) = ((0, 0), 0);
        self.last_hud = None;
        Ok(())
    }

    /// What the project has chosen goes to the renderer. Costs nothing while it stays the same.
    fn know_detail(&mut self) {
        self.options.detail = self.doc.detail;
        if let Some(r) = self.renderer.as_mut().filter(|r| r.options.detail != self.doc.detail) {
            r.set_detail(self.doc.detail);
        }
    }

    /// Give the memory of the graphics card back to the PC.
    fn let_card_go(&mut self) {
        if let Some(r) = self.renderer.take() {
            self.options = r.options;
        }
    }

    /// Wait until this engine may draw. A person who looks at the window never waits.
    fn need_turn(&mut self) -> Result<Option<Turn>, String> {
        if !self.hidden {
            return Ok(None);
        }
        self.rest = None;
        runs::wait_to_draw(self.in_use, LONGEST_PICTURE).map(Some)
    }
    /// Done with drawing. While the person needs the PC, the others have to leave a gap.
    fn end_turn(&mut self, turn: Option<Turn>, began: Instant) {
        if let (Some(t), true) = (turn, self.in_use) {
            self.rest = Some((t, Instant::now() + (began.elapsed() * 3).min(Duration::from_secs(2))));
        }
    }

    /// Once a second: what the person does, whether they want this to stop, and whether anybody still needs it.
    fn look_around(&mut self, now: Instant) {
        if self.rest.as_ref().is_some_and(|r| now >= r.1) {
            self.rest = None;
        }
        if now - self.last_look < Duration::from_secs(1) {
            return;
        }
        self.last_look = now;
        self.store.flush();
        let (open, playing) = (!self.hidden, self.play.is_some() && self.bench.is_none());
        if let Some(r) = &mut self.run {
            r.change(|e| (e.open, e.playing) = (open, playing));
        }
        if !self.background {
            return;
        }
        if now - self.last_call > Duration::from_secs(10) {
            // Should the icon have crashed or been closed, another one comes.
            self.last_call = now;
            tray::call();
        }
        let in_use = self.hidden && Load::now().is_some_and(|l| l.in_use);
        if in_use != self.in_use {
            self.in_use = in_use;
            self.set_pace();
        }
        let idle = self.hidden && self.shooter.is_none() && self.bench.is_none() && self.queue.is_none() && self.walk.is_none();
        if idle && now - self.last_drawn > if in_use { KEEP_CARD_IN_USE } else { KEEP_CARD } {
            self.let_card_go();
        }
        if (idle || self.hidden && self.shooter.is_some()) && now - self.last_asked > FORGOTTEN || self.run.as_ref().is_some_and(Run::told_to_stop) {
            self.keep_unsaved();
            self.quit = true;
        }
    }

    fn set_pace(&self) {
        pc::set_pace(match (self.hidden && self.bench.is_none(), self.in_use) {
            (false, _) => Pace::Full,
            (true, false) => Pace::Behind,
            (true, true) => Pace::Least,
        });
    }

    /// Only a person opens or hides the window. AI tools have no command for it.
    fn set_hidden(&mut self, hidden: bool) -> Result<(), String> {
        if !hidden {
            self.need_card()?;
            self.paused = false;
            self.pad.get_or_insert_with(Pad::start);
            self.window.set_minimized(false);
            self.window.set_visible(true);
            self.window.focus_window();
        }
        if hidden == self.hidden || self.bench.is_some() && hidden {
            return Ok(());
        }
        self.hidden = hidden;
        if let Some(s) = &mut self.shooter {
            s.set_alone(hidden);
        }
        self.editor.studio.silence();
        if hidden {
            self.capture(false);
            self.keys.clear();
            self.editor.flying = false;
            self.focused = false;
            self.window.set_fullscreen(None);
            self.window.set_visible(false);
            self.audio = None;
            (self.pad, self.held) = (None, Held::default());
        } else if !self.mute {
            self.audio = Audio::new();
            if self.play.is_some() {
                self.start_sound();
            }
        }
        if let Some(r) = &mut self.renderer {
            r.set_offscreen(hidden);
        }
        self.last_asked = Instant::now();
        self.set_pace();
        self.after_switch();
        Ok(())
    }

    /// A new game from the start of the open scene.
    fn start_play(&mut self, way: &Way) {
        self.still = None;
        // It goes on with the same group of players.
        let discord = self.play.take().map(|p| std::mem::take(&mut p.game_mut().world.discord)).unwrap_or_default();
        self.go_on(Before { discord, store: self.store.clone(), session: Session::default() }, None, way);
    }
    /// Play the open scene with what came before it, and as it was saved if it was.
    fn go_on(&mut self, before: Before, state: Option<(Snapshot, Option<Way>)>, way: &Way) {
        self.doc.commit();
        self.editor.studio.silence();
        self.need_person();
        let loaded = state.is_some();
        crate::roblox::tools::ready(&mut self.doc);
        let mut p = Play::after(before, &self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
        match state {
            Some((s, way)) => p.restore(&s, &self.doc.scene, way.as_ref()),
            None => p.arrive(way),
        }
        // Keys that are held down go on, so that a player who walks through a door doesn't stop.
        {
            let input = &mut p.game_mut().world.input;
            self.keys.iter().for_each(|k| input.press(&key_name(*k), true));
            hold(input, &self.held);
            input.end_step();
            input.take_jump();
        }
        if loaded {
            // A saved game goes on where it was, and not at the title screen.
            p.game_mut().world.menus.close();
        }
        if let Some(f) = &self.face {
            // Players know the game by its own name.
            let menus = &mut p.game_mut().world.menus;
            if menus.values.get("title") == Some(&json!(self.doc.scene.name)) {
                menus.set("title", json!(f.game.project.name));
            }
        }
        self.play = Some(p);
        self.know_settings();
        self.start_sound();
        if let Some(r) = self.renderer.as_mut().filter(|_| self.doc.plays_effects()) {
            r.warm_effects();
        }
        self.seen.1 = 0;
        self.editor.flying = false;
        self.after_switch();
    }
    /// Load the models that changes need first, so that objects can take their real size.
    fn look_from(&mut self, starter: &crate::starters::Starter) {
        self.editor.eye = starter.camera.0.into();
        self.editor.look_at(starter.camera.1.into());
    }
    /// Load the walking figure where the player can be seen.
    fn need_person(&mut self) {
        let p = &self.doc.scene.player;
        if matches!(p.kind, PlayerKind::FirstPerson | PlayerKind::None) || p.body.is_some() {
            return;
        }
        for name in crate::play::person_parts(p.outfit) {
            if std::rc::Rc::make_mut(&mut self.doc.library).need(Path::new(""), &name).unwrap_or(false) {
                self.doc.assets_revision += 1;
            }
        }
    }
    /// Get the sounds ready that the game needs, and start what can be heard from the beginning.
    fn start_sound(&mut self) {
        let (Some(a), Some(p)) = (&mut self.audio, &self.play) else { return };
        let w = &mut p.game_mut().world;
        a.begin(&self.doc.sounds(), &crate::studio::needed(&w.scene, &self.doc.scripts(), &w.own_sounds, &w.show.store));
        let music = crate::world::music(&w.scene);
        // What a script has already chosen as it started comes after this.
        w.sounds.insert(0, music);
        if let Some((name, volume)) = crate::world::ambience(&w.scene) {
            w.sounds.push(Sound { name, volume, pitch: 1.0, at: None, how: How::Loop });
        }
    }
    /// What scripts and menus have asked for in the last step.
    fn do_wishes(&mut self) {
        let wishes = self.play.as_ref().map(|p| std::mem::take(&mut p.game_mut().world.wishes)).unwrap_or_default();
        for wish in wishes {
            let done = match wish {
                Wish::Save { slot, label } => self.save_game(&slot, &label),
                // Everything else was asked for in the game that is over now.
                Wish::Load(slot) => match self.load_game(&slot) {
                    Ok(()) => return,
                    e => e,
                },
            };
            if let Err(e) = done {
                self.complain(&e);
            }
        }
    }
    fn complain(&mut self, e: &str) {
        let Some(p) = &self.play else { return };
        let g = &mut *p.game_mut();
        g.log.errors += 1;
        g.log.add(g.world.time, format!("error: {e}"));
    }
    fn save_game(&mut self, slot: &str, label: &str) -> Result<(), String> {
        if self.is_roblox() {
            return Err("games for Roblox save with a DataStore in their own scripts, such as saving.server".into());
        }
        let p = self.play.as_mut().ok_or("nothing is playing")?;
        p.save(slot, label, &self.doc.file, &self.doc.scene).map_err(|e| format!("the game could not be saved: {e}"))
    }
    /// Go on with a saved game, whatever is playing now.
    fn load_game(&mut self, slot: &str) -> Result<(), String> {
        let saved = self.store.read(slot)?;
        if saved.scene() != self.doc.file {
            if self.doc.unsaved() {
                return Err("the open scene has unsaved changes, so the saved game can't change to its own scene".into());
            }
            self.doc.load(saved.scene())?;
            self.editor.arrive(&self.doc);
        }
        let discord = self.play.take().map(|p| std::mem::take(&mut p.game_mut().world.discord)).unwrap_or_default();
        self.go_on(Before { discord, store: self.store.clone(), session: saved.session }, Some((saved.state, None)), &Way::default());
        if let Some(p) = &mut self.play {
            p.send("loaded", slot);
        }
        Ok(())
    }

    fn stop_play(&mut self) {
        if let Some(p) = &mut self.play {
            p.finish();
            let g = p.game();
            if g.world.roblox.is_some() || g.log.errors > 0 {
                self.editor.scripts.keep_log(&g.log.lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>());
            }
        }
        if let Some(p) = &self.play {
            self.editor.build_on(p.view());
        }
        self.play = None;
        self.store.flush();
        if let Some(a) = &mut self.audio {
            a.stop_all();
        }
        self.seen.1 = 0;
        if let Some(w) = self.walk.take() {
            let _ = w.reply.send(Err("playing was stopped".into()));
        }
        self.capture(false);
        self.after_switch();
    }
    fn after_switch(&mut self) {
        self.perf.clear();
        self.last_hud = None;
        self.playing_since = Instant::now();
    }

    /// Take or release the mouse.
    fn capture(&mut self, on: bool) {
        if on == self.captured {
            return;
        }
        if on {
            let locked = self.window.set_cursor_grab(CursorGrabMode::Locked);
            if locked.or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined)).is_err() {
                return;
            }
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        }
        self.window.set_cursor_visible(!on);
        self.captured = on;
        self.last_hud = None;
    }

    /// Keep the mouse in the window while a script wants that, as for views that move at the edges.
    fn hold_mouse(&mut self) {
        let wanted = !self.hidden && self.focused && !self.captured && self.play.as_ref().is_some_and(|p| {
            let w = &p.game().world;
            w.input.keep_mouse && !w.menus.has_menu()
        });
        if wanted != self.confined {
            self.confined = wanted;
            let _ = self.window.set_cursor_grab(if wanted { CursorGrabMode::Confined } else { CursorGrabMode::None });
        }
    }

    /// Whether playing takes the mouse. Games with a pointer leave it free.
    fn takes_mouse(&self) -> bool {
        self.play.as_ref().is_some_and(|p| {
            let g = p.game();
            let kind = g.player.settings.kind;
            // On Roblox the mouse is free for buttons, and the right button turns the view.
            kind.mouse_look() && g.world.roblox.as_ref().is_none_or(|r| r.holds_mouse || kind == PlayerKind::FirstPerson)
        })
    }
    fn is_roblox(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.game().world.roblox.is_some())
    }

    /// Tell scripts about a key or mouse button.
    /// The page with the buttons shows what is held, and may wait for a new one. Then nobody else gets it.
    fn heard(&mut self, name: &str, down: bool) -> bool {
        self.play.is_none() && self.editor.desk() == Some(Desk::Controls) && self.editor.controls.heard(&self.store, name, down)
    }
    fn tell(&self, name: String, down: bool) {
        let Some(p) = &self.play else { return };
        p.game_mut().world.input.press(&name, down);
    }

    fn mouse(&mut self, x: f32, y: f32) {
        if let Some(s) = &mut self.shooter {
            if self.captured {
                s.mouse(x.into(), y.into());
            }
            return;
        }
        if !self.captured {
            return;
        }
        match &mut self.play {
            Some(p) => {
                let t = self.store.taste();
                let speed = LOOK * t.mouse_speed;
                p.look(x * speed, if t.invert_look { -y } else { y } * speed);
            }
            None => self.editor.look(x * LOOK * 1.6, y * LOOK * 1.6),
        }
    }

    /// Whether the mouse is on the buttons that `bar` shows over a running game.
    fn over_bar(&self) -> bool {
        if self.face.is_some() {
            return false;
        }
        let (size, scale) = (self.window.inner_size(), self.window.scale_factor() as f32);
        let (x, y) = ((self.pointer.x - 0.5) * size.width as f32 / scale, self.pointer.y * size.height as f32 / scale);
        self.play.is_some() && self.bench.is_none() && !self.captured && !self.hidden && x.abs() < 226.0 && (12.0..68.0).contains(&y)
    }

    fn window_event(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        if self.shooter_event(el, &event) {
            return;
        }
        let to_ui = !(self.captured && matches!(event, WindowEvent::CursorMoved { .. }));
        if to_ui && !self.captured && frame::pulled(&self.window, &self.ctx, &event) {
            return;
        }
        if to_ui && self.egui.on_window_event(&self.window, &event).repaint {
            self.paint_at = Instant::now();
        }
        match event {
            WindowEvent::CloseRequested => self.close(el),
            WindowEvent::Resized(s) => {
                self.paint_at = Instant::now();
                if let Some(c) = &mut self.card {
                    c.resize(s.width, s.height);
                }
                if let Some(r) = &mut self.renderer {
                    r.resize(s.width, s.height);
                }
                self.last_hud = None;
            }
            WindowEvent::Focused(on) => {
                self.focused = on;
                if !on {
                    self.keys.clear();
                    self.editor.controls.let_go();
                    if let Some(p) = &self.play {
                        p.game_mut().world.input.let_go();
                    }
                    self.editor.flying = false;
                    self.capture(false);
                    // Whoever goes to another window wants the game to wait.
                    if self.face.is_some() && !self.has_menu() {
                        self.navigate(crate::menu::Nav::Pause);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let PhysicalSize { width: w, height: h } = self.window.inner_size();
                self.pointer = Vec2::new(position.x as f32 / w.max(1) as f32, position.y as f32 / h.max(1) as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let number = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => 2,
                    MouseButton::Back => 4,
                    MouseButton::Forward => 5,
                    _ => 3,
                };
                let down = state == ElementState::Pressed;
                if self.for_builder(&format!("mouse{number}"), down) {
                    return;
                }
                if self.new_button(&format!("mouse{number}"), down) || self.heard(&format!("mouse{number}"), down) {
                    // It is the new one for an action.
                } else if self.over_bar() || down && self.has_menu() {
                    // Meant for the buttons over the game or for its menu, not for the game.
                } else if self.takes_mouse() && self.bench.is_none() && down && !self.captured {
                    self.capture(true); // This click only takes the mouse.
                } else {
                    if number == 2 && self.is_roblox() && !self.takes_mouse() && self.bench.is_none() {
                        self.capture(down);
                    }
                    self.tell(format!("mouse{number}"), down);
                }
                if self.play.is_none() && button == MouseButton::Right && state == ElementState::Released {
                    self.editor.flying = false;
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.play.is_none() && self.editor.building() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(x, y) => if y == 0.0 { x } else { y },
                    MouseScrollDelta::PixelDelta(at) => at.y as f32 / 40.0,
                };
                let mods = self.mods();
                self.editor.wheel(lines, mods, &mut self.doc);
            }
            WindowEvent::MouseWheel { delta, .. } if self.is_roblox() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(at) => at.y as f32 / 40.0,
                };
                let far = self.doc.scene.roblox.as_ref().map_or(40.0, |r| r.camera_far / crate::roblox::STUDS);
                if let Some(p) = &self.play {
                    let s = &mut p.game_mut().player.settings;
                    s.camera_distance = (s.camera_distance * 0.88f32.powf(lines)).clamp(1.2f32.min(far), far.min(60.0));
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.play.is_some() && !self.has_menu() => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(at) => at.y as f32,
                };
                // Each notch is a short press.
                if up != 0.0 {
                    let name = if up > 0.0 { "wheel_up" } else { "wheel_down" };
                    self.tell(name.into(), true);
                    self.tell(name.into(), false);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return };
                if self.menu_key(key, &event) || !event.repeat && self.heard(&key_name(key), event.state == ElementState::Pressed) {
                    return;
                }
                if !event.repeat {
                    self.tell(key_name(key), event.state == ElementState::Pressed);
                }
                if event.state == ElementState::Released {
                    self.keys.remove(&key);
                    self.for_builder(&key_name(key), false);
                    return;
                }
                self.keys.insert(key);
                if event.repeat {
                    return;
                }
                // The window's own keys work there too.
                if !matches!(key, KeyCode::F1 | KeyCode::F5 | KeyCode::F11) && self.for_builder(&key_name(key), true) {
                    return;
                }
                match key {
                    KeyCode::F1 | KeyCode::F2 if self.face.is_some() => {}
                    KeyCode::F1 | KeyCode::F5 if self.bench.is_none() => {
                        if self.play.is_some() {
                            self.stop_play();
                        } else {
                            (self.play_soon, self.paint_at) = (true, Instant::now());
                        }
                    }
                    KeyCode::F2 if self.play.is_none() && self.bench.is_none() => {
                        let to = if self.editor.desk() == Some(Desk::Music) { Desk::Scene } else { Desk::Music };
                        self.editor.go_to(to);
                        self.paint_at = Instant::now();
                    }
                    KeyCode::F11 => {
                        let full = self.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                        self.window.set_fullscreen(full);
                    }
                    KeyCode::Escape if self.play.is_some() => self.capture(false),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A person closes the window. Changes that aren't saved are asked about first.
    fn close(&mut self, el: &ActiveEventLoop) {
        if self.background {
            return drop(self.set_hidden(true));
        }
        if self.face.is_some() {
            return el.exit();
        }
        if self.play.is_none() && self.bench.is_none() && self.editor.ask_first(&mut self.doc, Next::Close) {
            self.paint_at = Instant::now();
            return;
        }
        self.remember_last();
        self.keep_unsaved();
        el.exit();
    }

    /// The same as the program closes. Without a picture it closes all the same.
    fn remember_last(&mut self) {
        if self.editor.in_world()
            && self.play.is_none()
            && let Err(e) = self.remember(&self.doc.file.clone())
        {
            eprintln!("{e}");
        }
    }

    /// Changes that were never saved go into a file of their own when the window closes.
    fn keep_unsaved(&mut self) {
        self.doc.commit();
        if self.doc.unsaved() {
            // Two tests may have changed the same scene in different ways.
            let test = if self.name == remote::MAIN { String::new() } else { format!("-{}", self.name) };
            let name: String = format!("{}{test}-unsaved", self.doc.file).chars().rev().take(64).collect::<Vec<_>>().into_iter().rev().collect();
            match self.doc.save(Some(&name)) {
                Ok(f) => println!("Your unsaved changes are in {f}"),
                Err(e) => eprintln!("{e}"),
            }
        }
    }

    /// The limit on frames right now, if there is one.
    fn cap(&self) -> Option<f32> {
        if let Some(s) = self.shooter.as_ref().filter(|_| !self.hidden) {
            return if self.focused { s.cap() } else { Some(BACKGROUND_FPS) };
        }
        if self.queue.is_some() {
            return Some(10.0);
        }
        if self.hidden && self.bench.is_none() {
            return Some(if self.play.is_some() { HIDDEN_PLAY_FPS } else { HIDDEN_EDIT_FPS });
        }
        if self.renderer.is_none() {
            return Some(WAITING_FPS);
        }
        match (self.bench.is_some(), self.focused, self.play.is_some()) {
            (true, ..) => None,
            (_, true, true) => Some(self.doc.detail.fps_limit).filter(|l| *l > 0).map(|l| l as f32),
            (_, true, false) => Some(EDITOR_FPS),
            (_, false, _) => Some(BACKGROUND_FPS),
        }
    }
    /// Nothing moves by itself, so the window is only painted when something happens.
    fn calm(&self) -> bool {
        !self.hidden && self.shooter.is_none() && self.shooter_soon.is_none() && self.play.is_none() && self.bench.is_none() && self.queue.is_none() && self.making.is_none() && self.face.is_none() && self.editor.calm()
    }
    fn wait_until(&self) -> Option<Instant> {
        if self.calm() {
            // Once a second there is a look around in any case.
            let due = self.paint_at.max(self.last_frame + Duration::from_micros(6900)).min(self.last_frame + Duration::from_secs(1));
            return (Instant::now() < due).then_some(due);
        }
        let due = self.last_frame + Duration::from_secs_f32(1.0 / self.cap()?);
        (Instant::now() < due).then_some(due)
    }

    /// What happened on the gamepad goes to the game.
    fn read_pad(&mut self) {
        let Some(news) = self.pad.as_ref().and_then(Pad::take) else { return };
        // Another program may be in front, and it may be for that.
        self.held = if self.focused { news.held } else { Held { buttons: Default::default(), sticks: Default::default(), triggers: Default::default(), ..news.held } };
        let presses = self.pad_in_menus(&news.presses);
        if let Some(p) = self.play.as_ref().filter(|_| self.focused && self.bench.is_none()) {
            let input = &mut p.game_mut().world.input;
            presses.iter().for_each(|(name, down)| input.press(name, *down));
            hold(input, &self.held);
        } else if self.focused {
            for (name, down) in &news.presses {
                // The triggers are looked at with their strength.
                if matches!(*name, "pad_lt" | "pad_rt") || !self.for_builder(name, *down) {
                    self.heard(name, *down);
                }
            }
        }
        if self.play.is_some() && self.editor.building() && news.presses.contains(&("pad_back", true)) {
            self.stop_play();
        }
    }

    /// What the player wants, from the keys and sticks that belong to it.
    fn moves(&mut self, dt: f32) -> Input {
        let Some(p) = &mut self.play else { return Input::default() };
        let (m, jump, dash, turn) = {
            let g = &mut *p.game_mut();
            let i = &mut g.world.input;
            (i.moves(), i.take_jump(), i.take_dash(), self.store.controls().stick_turn)
        };
        if m.look != Vec2::ZERO && self.bench.is_none() {
            let t = self.store.taste();
            // Small movements aim, and large ones turn quickly. Up and down needs less than all around.
            let speed = m.look * m.look.length() * turn.to_radians() * t.stick_speed * dt;
            p.look(speed.x, if t.invert_look { speed.y } else { -speed.y } * 0.62);
        }
        Input { walk: m.walk, run: m.run, jump, let_go: !m.jump, hold: m.jump, crouch: m.crouch, dash }
    }

    fn key(&self, k: KeyCode) -> f32 {
        self.keys.contains(&k) as u32 as f32
    }
    fn shift(&self) -> bool {
        self.keys.contains(&KeyCode::ShiftLeft)
    }

    fn mods(&self) -> Mods {
        let any = |a, b| self.keys.contains(&a) || self.keys.contains(&b);
        Mods { shift: any(KeyCode::ShiftLeft, KeyCode::ShiftRight), ctrl: any(KeyCode::ControlLeft, KeyCode::ControlRight), alt: any(KeyCode::AltLeft, KeyCode::AltRight) }
    }
    /// Somebody builds from inside the map: fly with the keys or the sticks of a gamepad.
    fn build(&mut self, dt: f32) {
        let m = self.mods();
        let on = |b: &str| self.held.buttons.contains(b) as u32 as f32;
        let dead = |v: Vec2| if v.length() < 0.16 { Vec2::ZERO } else { v };
        let (go, turn) = (dead(self.held.sticks[0]), dead(self.held.sticks[1]));
        let keys = if m.ctrl { Vec3::ZERO } else {
            // Q and E turn what is in the hand, and lead down and up without anything in it.
            let (e, q) = if self.editor.carrying() { (0.0, 0.0) } else { (self.key(KeyCode::KeyE), self.key(KeyCode::KeyQ)) };
            Vec3::new(self.key(KeyCode::KeyD) - self.key(KeyCode::KeyA), self.key(KeyCode::Space) + e - self.key(KeyCode::KeyC) - q, self.key(KeyCode::KeyS) - self.key(KeyCode::KeyW))
        };
        let wish = keys + Vec3::new(go.x, on("pad_rb") - on("pad_lb"), -go.y);
        if turn != Vec2::ZERO && self.editor.takes_mouse() {
            let t = self.store.taste();
            let speed = turn * turn.length() * self.store.controls().stick_turn.to_radians() * t.stick_speed * dt;
            self.editor.look(speed.x, if t.invert_look { speed.y } else { -speed.y } * 0.62);
        }
        self.editor.step_building(dt, wish, m.shift || on("pad_ls") > 0.0, self.held.triggers, &mut self.doc);
    }
    /// A button goes to whoever builds from inside the map. Says whether there is somebody.
    fn for_builder(&mut self, name: &str, down: bool) -> bool {
        let building = self.play.is_none() && self.editor.building();
        if building {
            let mods = self.mods();
            self.editor.press(name, down, mods, &mut self.doc);
            self.paint_at = Instant::now();
        }
        building
    }

    /// `picture` asks for a drawn frame even when there is no window.
    fn frame(&mut self, picture: bool, el: &ActiveEventLoop) -> Result<(), String> {
        if let Some(r) = &self.renderer {
            r.input_read();
        }
        let now = Instant::now();
        self.look_around(now);
        self.hold_mouse();
        self.move_up(now);
        self.join_card(false)?;
        if self.shooter_frame(now)? {
            return Ok(());
        }
        self.know_detail();
        if self.play_soon && self.renderer.is_some() {
            self.play_soon = false;
            let way = self.editor.start_here(&self.doc);
            self.play_scene(&way);
            self.capture(self.takes_mouse());
        }
        if self.calm() && !picture && now < self.paint_at {
            self.last_frame = now;
            return Ok(());
        }
        self.paint_at = now + Duration::from_secs(3600);
        if self.hidden && self.bench.is_none() && !picture {
            self.paused = self.play.is_some() && runs::measuring();
            if self.paused {
                self.last_frame = now;
                return Ok(());
            }
        }
        let real = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        let dt = if self.still.is_some() && self.play.is_some() { 0.0 } else { real.min(0.1) };

        self.read_pad();
        let mut input = self.moves(dt);
        if let Some(w) = &mut self.walk {
            // What a tool holds down counts like the keys of a player.
            let held = if w.keys.is_empty() { Input::default() } else { input };
            input = Input { jump: w.input.jump || held.jump, hold: w.input.hold || held.hold, crouch: held.crouch, dash: held.dash, ..w.input };
            if let Some(p) = &self.play
                && !w.keys.is_empty()
            {
                let keys = &mut p.game_mut().world.input;
                for k in &w.keys {
                    keys.press(k, true);
                }
            }
            w.input.jump = false;
            w.left -= dt;
        }
        if self.play.is_some() {
            self.advance(now, dt, if self.bench.is_some() { Input::default() } else { input }, el)?;
        } else {
            self.capture(self.editor.flying || self.focused && self.editor.takes_mouse());
            if self.editor.building() {
                self.build(dt);
            } else if self.editor.flying {
                let up = self.key(KeyCode::KeyE) - self.key(KeyCode::KeyQ);
                let fast = self.shift();
                let (right, back) = (self.key(KeyCode::KeyD) - self.key(KeyCode::KeyA), self.key(KeyCode::KeyS) - self.key(KeyCode::KeyW));
                self.editor.fly(dt, Vec3::new(right, up, back), fast);
            }
        }
        if self.walk.as_ref().is_some_and(|w| w.left <= 0.0)
            && let Some(w) = self.walk.take()
        {
            if let Some(p) = &self.play {
                for k in &w.keys {
                    p.game_mut().world.input.press(k, false);
                }
            }
            let mut result = self.player();
            merge(&mut result, self.log(20));
            let _ = w.reply.send(Ok(result));
        }

        self.tell_discord();
        self.step_assets();
        self.editor.step(dt, &self.doc);
        self.sync();
        self.sync_effects(now);
        if let Some(a) = self.audio.as_mut().filter(|_| self.play.is_none()) {
            // A sound that was asked for in the editor may have been made by now.
            a.listen(Vec3::ZERO, Vec3::X);
        }
        if self.hidden && self.bench.is_none() && !picture {
            return Ok(());
        }
        self.interface(now, el)?;
        let view = self.view();
        let exposure = self.exposure();
        let scene = self.play.is_some() || self.bench.is_some() || picture || self.editor.shows_scene();
        // The game's own time, so that patterns and water stand still and move on together with everything else.
        let time = self.time();
        let Some(renderer) = &mut self.renderer else {
            if let Some(c) = &mut self.card {
                c.show()?;
                self.show_window();
            }
            return Ok(());
        };
        let drawn = if scene { renderer.render(&view, time as f32, exposure)? } else { renderer.render_interface()? };
        let waited = renderer.waited;
        // Without a graphics card one picture can take longer than it is kept, so this counts from its end.
        self.last_drawn = Instant::now();
        self.show_window();
        if !drawn {
            // Minimised or covered. Don't spin.
            std::thread::sleep(Duration::from_millis(5));
        }
        let cpu = (now.elapsed().as_secs_f32() - waited).max(0.0);
        self.perf.add(real, cpu);
        self.bench_frame(real, cpu, drawn);
        Ok(())
    }

    fn exposure(&self) -> f32 {
        self.editor.stage().filter(|_| self.play.is_none()).map_or(self.doc.scene.environment.exposure, |s| s.scene.environment.exposure)
    }

    fn show_window(&mut self) {
        if !self.shown {
            self.shown = true;
            self.window.set_visible(true);
            self.window.focus_window();
            self.paint_at = Instant::now();
        }
    }

    /// Friends see what a person plays, never what an AI tool tries out without a window.
    fn tell_discord(&mut self) {
        let settings = &self.doc.discord;
        let seen = !self.hidden && self.bench.is_none() && !settings.application_id.is_empty();
        let (true, Some(p)) = (seen, &self.play) else {
            if let Some(d) = &mut self.discord {
                d.rest();
            }
            return;
        };
        if !self.discord.as_ref().is_some_and(|d| d.is_for(&settings.application_id)) {
            if settings.start_from_invites
                && let Err(e) = discord::start_from_invites(&settings.application_id, &self.doc.root)
            {
                eprintln!("{e}");
            }
            self.discord = Some(Discord::new(&settings.application_id));
        }
        if let Some(d) = &mut self.discord {
            d.update(&mut p.game_mut().world.discord, settings, &self.doc.scene.name);
        }
    }

    /// What moves by itself in a picture goes by this.
    fn time(&self) -> f64 {
        self.film_time.map(f64::from).or(self.still.filter(|_| self.play.is_some())).unwrap_or_else(|| self.started.elapsed().as_secs_f64())
    }

    /// One frame of the running game.
    fn advance(&mut self, now: Instant, dt: f32, input: Input, el: &ActiveEventLoop) -> Result<(), String> {
        let Some(p) = &mut self.play else { return Ok(()) };
        if p.scripts().is_some() {
            let mut at = Vec2::new(self.pointer.x * 2.0 - 1.0, 1.0 - self.pointer.y * 2.0);
            let view = p.view();
            let tall = (view.fov * 0.5).tan();
            let size = self.window.inner_size();
            let aspect = size.width.max(1) as f32 / size.height.max(1) as f32;
            // Where the view doesn't turn, the right stick points from the middle, where the player is.
            if let Some(a) = p.game().world.input.aim().filter(|_| !p.game().player.settings.kind.mouse_look()) {
                at = a * Vec2::new(0.6 / aspect, 0.6);
            }
            let dir = view.rot * Vec3::new(at.x * tall * aspect, at.y * tall, -1.0).normalize();
            let i = &mut p.game_mut().world.input;
            (i.pointer, i.mouse, i.aspect) = ((view.eye, dir), self.pointer, aspect);
        }
        if let Some(r) = &mut p.game_mut().world.roblox {
            let (size, scale) = (self.window.inner_size(), self.window.scale_factor() as f32);
            r.size = [size.width as f32 / scale, size.height as f32 / scale];
            r.mouse = [self.pointer.x * r.size[0], self.pointer.y * r.size[1]];
        }
        p.update(dt, input);
        self.mind_menus(el);
        let Some(p) = &mut self.play else { return Ok(()) };
        let (sounds, next, words, wishes) = {
            let w = &mut p.game_mut().world;
            if let Some([strong, fine, seconds]) = w.rumble.take()
                && let (Some(pad), true) = (&self.pad, w.input.with_pad)
            {
                let k = self.store.taste().rumble;
                pad.shake([strong * k, fine * k, seconds]);
            }
            (std::mem::take(&mut w.sounds), w.next_scene.take(), std::mem::take(&mut w.texts_changed), !w.wishes.is_empty())
        };
        if let Some(a) = &mut self.audio {
            let view = p.view();
            {
                let g = p.game();
                let ear = if g.player.exists() && g.camera.is_none() && g.cutscene.as_ref().is_none_or(|c| !c.cut.films()) { g.player.feet() + Vec3::Y * g.player.settings.height * 0.9 } else if let (Some(_), Some([_, (eye, to)])) = (g.world.played, g.camera) {
                    // From high above one hears what is going on below.
                    eye.lerp(to, 0.8)
                } else { view.eye };
                let t = self.store.taste();
                a.set_volume(g.world.scene.sound.volume * t.volume, t.music_volume);
                a.listen(ear, view.rot * Vec3::X);
                if now - self.last_listen > LISTEN_AROUND {
                    self.last_listen = now;
                    let far = |d: Vec3| g.world.ray(ear, d, 40.0, |who| who == PLAYER).map_or(40.0, |h| h.distance);
                    let walls = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].map(far).iter().sum::<f32>() / 4.0;
                    a.surroundings(far(Vec3::Y) < 40.0, walls);
                }
            }
            sounds.into_iter().for_each(|s| a.play(s));
        }
        if words {
            self.last_hud = None;
        }
        if let Some((slot, result)) = self.store.written() {
            match &result {
                Ok(()) => p.send("saved", &slot),
                Err(_) => p.send("save_failed", &slot),
            }
            if let Err(e) = result {
                self.complain(&e);
            }
            self.know_saves();
        }
        if wishes {
            self.do_wishes();
        }
        let Some(p) = &mut self.play else { return Ok(()) };
        if let Some((name, way)) = next {
            let done = if self.doc.unsaved() {
                Err("the open scene has unsaved changes".into())
            } else {
                // First, because what it is like now is compared with the scene that is still open.
                let before = p.leave(&way, &self.doc.file, &self.doc.scene);
                self.doc.load(&name).map(|_| before)
            };
            match done {
                Ok(mut before) => {
                    let state = before.session.kept.remove(&name).map(|s| (s, Some(way.clone())));
                    self.go_on(before, state, &way);
                }
                Err(e) => self.complain(&format!("load_scene(\"{name}\"): {e}")),
            }
        } else if self.bench.is_none() && now - self.last_script_check > LOOK_FOR_NEW_SCRIPTS {
            self.last_script_check = now;
            if p.scripts().is_some_and(script::Scripts::outdated) {
                p.rebuild(&self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
                self.last_hud = None;
            }
        }
        Ok(())
    }

    /// Pictures of some moments of the cutscene in `film`, side by side in the order of the times, three in a row.
    fn moments(&mut self, times: &[f32], el: &ActiveEventLoop) -> Result<(render::Image, Vec<Value>), String> {
        let (mut all, mut seen) = (vec![], vec![]);
        self.with_editor = false;
        for (i, t) in times.iter().enumerate() {
            let Some(f) = &mut self.film else { break };
            f.seek(*t);
            self.film_time = Some(*t);
            if let Some(r) = &mut self.renderer {
                r.hurry();
            }
            self.frame(true, el)?;
            self.frame(true, el)?;
            let (view, time, exposure) = (self.view(), *t, self.exposure());
            let renderer = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
            for _ in 0..renderer.frames_to_settle() {
                renderer.render(&view, time, exposure)?;
            }
            let mut image = renderer.screenshot(false)?;
            let over = self.film.as_ref().map(|f| f.run.overlay()).unwrap_or_default();
            over.stain(&mut image);
            while image.width > if times.len() > 1 { 720 } else { 1600 } {
                image = image.half();
            }
            seen.push(json!({ "picture": i + 1, "at": t, "words": over.words.map(|(who, text)| if who.is_empty() { text } else { format!("{who}: {text}") }) }));
            all.push(image);
        }
        Ok((render::Image::sheet(&all, 3), seen))
    }

    /// The last lines that scripts have written, while playing.
    fn log(&self, count: usize) -> Value {
        let Some(p) = &self.play else { return json!({}) };
        let g = p.game();
        if g.log.lines.is_empty() && p.scripts().is_none() && g.world.heard.is_empty() && g.world.menus.is_empty() {
            return json!({});
        }
        let skip = g.log.lines.len().saturating_sub(count);
        let lines: Vec<String> = g.log.lines.iter().skip(skip).map(|(t, l)| format!("{t:.2}s {l}")).collect();
        let texts: serde_json::Map<String, Value> = g.world.texts.iter().map(|(k, t)| (k.clone(), json!(t.text))).collect();
        json!({ "log": lines, "script_errors": g.log.errors, "texts_on_screen": texts, "screens_open": g.world.menus.names(), "values_on_screens": g.world.menus.told(),
            "last_sounds": g.world.heard.iter().map(|(t, n)| format!("{t:.2}s {n}")).collect::<Vec<_>>() })
    }

    fn view(&self) -> View {
        if let Some(b) = &self.bench {
            return self.route(b.age);
        }
        match &self.play {
            Some(p) => p.view(),
            None => self.film.as_ref().and_then(Preview::view).unwrap_or_else(|| self.editor.view()),
        }
    }

    /// Show the visual effects as they are at this moment.
    fn sync_effects(&mut self, now: Instant) {
        let Some(r) = &mut self.renderer else { return };
        if let Some(p) = &self.play {
            return r.set_effects(&p.effects());
        }
        let time = self.film_time.map_or_else(|| (now - self.started).as_secs_f64(), f64::from);
        let stage = self.editor.stage().filter(|_| self.bench.is_none());
        r.set_effects(&stage.map_or_else(|| self.doc.scene_effects(time), |s| s.effects.clone()));
    }

    /// Bring the graphics card up to date with the scene.
    /// Small pictures and assets that are on their way for the page Assets.
    fn step_assets(&mut self) {
        let shop = &mut self.doc.simready;
        if let Some((i, r)) = shop.step(Rc::make_mut(&mut self.doc.library)) {
            self.doc.assets_revision += r.is_ok() as u64;
            self.editor.assets.arrived(i, &r);
        }
    }

    fn sync(&mut self) {
        if self.play.is_some() && self.seen.1 != self.doc.revision {
            self.need_person();
        }
        // A running game has to hear about a change, also when new models came with it.
        let rebuild = self.seen.1 != 0 && self.seen.1 != self.doc.revision;
        let renderer = &mut self.renderer;
        if let Some(renderer) = renderer
            && (self.seen.0 != self.doc.assets_revision || renderer.pictures_wanted)
        {
            self.seen = (self.doc.assets_revision, 0);
            // The walking figure is loaded when playing starts, and changes no light. Other models come with a change of the scene.
            if renderer.pictures_wanted {
                self.lit = 0;
            }
            let models: Vec<_> = self.doc.library.models.iter().map(|m| &m.1).collect();
            let surfaces: Vec<_> = self.doc.library.surfaces.iter().map(|m| &m.1).collect();
            renderer.set_models(&models, &surfaces);
            renderer.set_style(&self.doc.style);
        }
        // The editor may show something other than the scene, such as a character on its own.
        let stage = if self.play.is_none() && self.bench.is_none() { self.editor.stage() } else { None };
        let revision = stage.map_or(self.doc.revision, |s| s.revision);
        let film = if self.play.is_none() && self.bench.is_none() { self.film.as_ref().or(self.editor.film()) } else { None };
        let film_changed = std::mem::replace(&mut self.film_seen, film.map_or(0, |f| f.stamp)) != film.map_or(0, |f| f.stamp);
        if film_changed && film.is_none() {
            // Back to the scene as it is.
            self.seen.1 = 0;
        }
        let map_view = if self.play.is_none() && self.bench.is_none() { self.editor.map_view() } else { (false, false) };
        if std::mem::replace(&mut self.map_view, map_view) != map_view {
            self.seen.1 = 0;
        }
        let changed = self.seen.1 != revision;
        if changed {
            if rebuild
                && let Some(p) = &mut self.play
            {
                p.rebuild(&self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
            }
            self.seen.1 = revision;
            if let Some(renderer) = renderer {
                let scene = stage.map_or(&self.doc.scene, |s| &s.scene);
                renderer.folder.clone_from(&self.doc.root);
                let even = map_view.1.then(|| crate::editor::even_light(&scene.environment));
                renderer.set_environment(even.as_ref().unwrap_or(&scene.environment), doc::room(scene), scene.spawn.into());
            }
            if !self.program && self.face.is_none() {
                let star = if self.doc.unsaved() { "*" } else { "" };
                self.window.set_title(&format!("{}{star}", self.doc.scene.name));
            }
        }
        let Some(renderer) = renderer else { return };
        let same_light = !changed || self.lit == revision;
        self.lit = revision;
        renderer.fine = stage.is_some();
        match (&self.play, stage) {
            (Some(p), _) => p.with_land(|l| renderer.set_land(l)),
            (None, Some(s)) => renderer.set_land(s.scene.land.as_ref()),
            (None, None) => renderer.set_land(self.doc.scene.land.as_ref()),
        }
        match (&mut self.play, stage) {
            (Some(p), _) => {
                let now = Instant::now();
                if changed || now - self.last_follow >= FOLLOW_EVERY && p.take_moved() {
                    self.last_follow = now;
                    let doc = &self.doc;
                    p.draw(|scene, poses, figures, more| {
                        let mut shown = vec![];
                        let mut items = doc.items(&scene.objects, poses, figures, &mut shown);
                        items.extend(doc.items(more, &Default::default(), figures, &mut shown));
                        items.extend_from_slice(doc.strew(&mut self.strewn, scene));
                        renderer.set_items(&items, &shown, same_light);
                        renderer.set_lights(&doc.lights(&scene.objects, poses));
                    });
                }
            }
            (None, Some(s)) if s.hands.is_some() => {
                if let Some(show) = s.hands.as_ref().filter(|h| changed || std::mem::replace(&mut self.hands_seen, h.changes) != h.changes) {
                    crate::arms::tools::draw(&self.doc, renderer, show);
                    if changed {
                        renderer.set_lights(&self.doc.lights(&show.scene().objects, &Default::default()));
                    }
                }
            }
            (None, Some(s)) if changed || s.moving() => {
                let mut shown = vec![];
                let items = self.doc.items(&s.scene.objects, &Default::default(), &s.figures(&self.doc), &mut shown);
                renderer.set_items(&items, &shown, same_light);
                if changed {
                    renderer.set_lights(&self.doc.lights(&s.scene.objects, &Default::default()));
                }
            }
            (None, None) if film.is_some_and(|f| changed || film_changed || f.world.moving) => {
                let (doc, f) = (&self.doc, film.expect("looked at just now"));
                let (mut shown, poses) = (vec![], f.world.poses(1.0));
                let mut items = doc.items(&f.world.scene.objects, &poses, &f.world.figures(1.0), &mut shown);
                items.extend_from_slice(doc.strew(&mut self.strewn, &f.world.scene));
                renderer.set_items(&items, &shown, same_light);
                renderer.set_lights(&doc.lights(&f.world.scene.objects, &poses));
            }
            (None, None) if changed => {
                let still = Default::default();
                // Somebody who paints a map looks into it from above.
                let open: Option<Vec<_>> = map_view.0.then(|| crate::plan::without_roofs(&self.doc.scene.objects)).flatten();
                let objects = open.as_ref().unwrap_or(&self.doc.scene.objects);
                let mut shown = vec![];
                let mut items = self.doc.items(objects, &still, &Default::default(), &mut shown);
                items.extend_from_slice(self.doc.strew(&mut self.strewn, &self.doc.scene));
                renderer.set_items(&items, &shown, same_light);
                renderer.set_lights(&self.doc.lights(objects, &still));
            }
            _ => {}
        }
    }

    fn interface(&mut self, now: Instant, el: &ActiveEventLoop) -> Result<(), String> {
        let playing = self.play.is_some() || self.bench.is_some();
        // While playing, the counter is redrawn a few times a second. The picture of it is kept in between.
        let every = self.rest_of_interface();
        let overlay = self.play.as_ref().filter(|_| self.bench.is_none()).map(Play::overlay).unwrap_or_default();
        let every = if overlay == self.overlay { every } else { every.min(Duration::from_millis(16)) };
        if playing && self.last_hud.is_some_and(|t| now - t < every) {
            return Ok(());
        }
        if self.last_hud.is_none_or(|t| now - t >= every) {
            self.stats = self.perf.stats();
            self.last_hud = Some(now);
        }
        // Without a window there is only the scene, unless the picture is meant to show the editor.
        if !playing && self.hidden && !self.with_editor {
            if let Some(r) = &mut self.renderer {
                r.set_pane(None);
            }
            return Ok(());
        }
        self.overlay = overlay;
        let raw = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx.clone();
        let mut asks = frame::Asks::default();
        let mut actions = vec![];
        let native = self.window.scale_factor() as f32;
        let size = self.window.inner_size();
        let points = egui::vec2(size.width as f32, size.height as f32) / native;
        ctx.set_zoom_factor(if playing { 1.0 } else { railshot_front::home::zoom(points) });
        let out = if let Some(p) = &self.play {
            let game = p.game();
            // Chosen moments are for pictures, where neither belongs.
            let hint = self.still.is_none() && !self.in_menu && (!self.captured || self.playing_since.elapsed() < Duration::from_secs(8));
            let counter = self.still.is_none() && self.face.as_ref().is_none_or(|f| f.game.project.show_fps);
            let (hint, makers) = (hint && game.cutscene.is_none() && self.face.is_none(), self.face.is_none());
            let filmed = game.cutscene.as_ref().is_some_and(|c| c.cut.films());
            let overlay = &self.overlay;
            let (stats, bench, captured, near) = (self.stats, self.bench.is_some(), self.captured, self.pointer.y < 0.12);
            drop(game);
            let (elsewhere, mut first, time) = (captured || self.over_bar(), true, self.time());
            ctx.run_ui(raw, |ui| {
                asks = frame::Asks::default();
                overlay.paint(&ui.ctx().layer_painter(egui::LayerId::background()), ui.ctx().content_rect(), 0);
                hud(ui, counter.then_some(&stats), hint && !bench, captured, &p.game());
                // The closure may run twice, and nobody presses twice.
                let hand = if std::mem::take(&mut first) { menus::hand(ui.ctx(), elsewhere) } else { Default::default() };
                let menus = &mut p.game_mut().world.menus;
                if !menus.is_empty() {
                    let layer = ui.ctx().layer_painter(egui::LayerId::background());
                    menus.at_once = self.hidden;
                    menus.filmed = filmed;
                    menus.draw(&layer, ui.ctx().content_rect(), time, &hand);
                }
                if makers && !captured && !bench && near {
                    actions = bar(ui, &mut asks);
                }
            })
        } else if let Some(f) = &mut self.face {
            ctx.run_ui(raw, |ui| f.starting(ui))
        } else {
            let r = self.renderer.as_ref();
            let facts = Facts {
                perf: &self.perf,
                stats: self.stats,
                gpu: r.map_or(Default::default(), |r| r.gpu_times),
                triangles: r.map_or(0, |r| r.triangles),
                draw_calls: r.map_or(0, |r| r.draw_calls),
                adapter: r.map_or("", |r| &r.adapter_name),
                quality: r.map_or(self.options.quality, |r| r.options.quality),
                upscale: r.map_or(self.options.upscale, |r| r.options.upscale),
                dlss: r.and_then(|r| r.dlss()),
                reflex: r.and_then(|r| r.reflex()),
                rays: r.filter(|r| r.can_trace()).map(|r| r.options.rays),
                ready: r.is_some(),
                store: &self.store,
                pad: &self.held,
            };
            if let Some((n, _)) = self.note.take() {
                self.editor.say(&ctx, &n);
            }
            let (editor, doc, window) = (&mut self.editor, &mut self.doc, &self.window);
            // The closure may run twice, so what it asks for is only kept from the last time.
            ctx.run_ui(raw, |ui| {
                asks = frame::Asks::default();
                actions = editor.show(ui, doc, &facts, &mut asks);
                if let Some(c) = frame::edge_cursor(window, ui.ctx()) {
                    ui.ctx().set_cursor_icon(c);
                }
            })
        };
        if let Some(out) = self.editor.studio.out.take() {
            match &mut self.audio {
                Some(a) => a.play_live(out),
                None => {
                    self.editor.studio.silence();
                    self.note = Some(("There is no sound output".into(), now));
                }
            }
        }
        if !self.captured && !self.hidden {
            self.egui.handle_platform_output(&self.window, out.platform_output);
        }
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        // Before the picture gets the size for the next page, as long as the scene is still in it.
        if let Some(scene) = self.editor.left_scene.take() {
            self.remember(&scene)?;
        }
        if let Some(r) = &mut self.renderer {
            let pane = if playing { None } else { self.editor.pane(out.pixels_per_point) };
            self.editor.picture = r.set_pane(pane);
            r.set_ui(out.textures_delta, jobs, out.pixels_per_point);
        } else if let Some(c) = &mut self.card {
            c.set_ui(out.textures_delta, jobs, out.pixels_per_point);
        }
        if !self.hidden {
            frame::obey(&self.window, &asks);
            if asks.close {
                self.close(el);
            }
        }
        for a in actions {
            self.act(a, now, el)?;
        }
        if self.play.is_none() {
            self.sync();
        }
        Ok(())
    }

    fn act(&mut self, a: Action, now: Instant, el: &ActiveEventLoop) -> Result<(), String> {
        let note = match a {
            Action::Play => {
                self.play_soon = true;
                None
            }
            Action::Edit => {
                self.stop_play();
                None
            }
            Action::Again => {
                self.restart_game();
                None
            }
            Action::Full => {
                let full = self.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                self.window.set_fullscreen(full);
                None
            }
            Action::Quality(q) => {
                self.renderer.as_mut().map(|r| r.set_quality(q));
                None
            }
            Action::Upscale(u) => {
                self.renderer.as_mut().map(|r| r.set_upscale(u));
                None
            }
            Action::Dlss(on) => {
                self.renderer.as_mut().map(|r| r.set_dlss(on));
                None
            }
            Action::Reflex(mode) => {
                self.renderer.as_mut().map(|r| r.set_reflex(mode));
                None
            }
            Action::Rays(on) => {
                self.renderer.as_mut().map(|r| r.set_rays(on));
                None
            }
            Action::Note(n) => Some(n),
            Action::Hear(name, volume) => {
                if let Some(a) = &mut self.audio {
                    a.begin(&self.doc.sounds(), std::slice::from_ref(&name));
                    a.play(crate::world::Sound { at: None, ..crate::world::Sound::once(name, volume, Vec3::ZERO) });
                }
                None
            }
            Action::Choose { folder } => choose(&self.window, folder).map(|path| self.editor.bring_in(&mut self.doc, &path)),
            Action::ChooseMotion => choose_motion(&self.window).map(|p| self.editor.bring_motions(&mut self.doc, &[p])),
            Action::BringIn(paths) if self.editor.desk() == Some(Desk::Motions) || paths.iter().all(|p| is_motion(p)) => {
                self.editor.go_to(Desk::Motions);
                Some(self.editor.bring_motions(&mut self.doc, &paths))
            }
            Action::BringIn(paths) if paths.iter().any(|p| is_place(p)) => {
                let said = paths.iter().find(|p| is_place(p)).map_or(Err("there is no place".into()), |p| self.bring_place(p));
                self.editor.go_to(Desk::Scene);
                self.editor.roblox.said = Some(said.clone());
                Some(said.unwrap_or_else(|e| format!("It didn't work: {e}")))
            }
            Action::BringIn(paths) if paths.iter().any(|p| is_unreal(p)) => {
                self.editor.go_to(Desk::Unreal);
                paths.iter().find(|p| is_unreal(p)).and_then(|p| {
                    use crate::editor::unreal::What;
                    self.bring_unreal(p, if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { What::Look } else { What::All })
                })
            }
            Action::BringIn(paths) => Some(paths.iter().map(|p| self.editor.bring_in(&mut self.doc, p)).collect::<Vec<String>>().join(". ")),
            Action::Sky => choose_sky(&self.window).map(|from| match crate::dome::bring(&self.doc.root, &from) {
                Ok(name) => {
                    let said = format!("The sky '{name}' lights the scene now");
                    self.doc.commit();
                    self.doc.edit_environment(crate::scene::Environment { hdri: name, ..self.doc.scene.environment.clone() });
                    self.doc.commit();
                    said
                }
                Err(e) => format!("It didn't work: {e}"),
            }),
            Action::Portrait(name) => {
                // The person is looking at it right now, so a picture costs one more copy.
                let exposure = self.editor.stage().map_or(1.0, |s| s.scene.environment.exposure);
                if let Some(i) = self.still(self.editor.portrait_view(), exposure)? {
                    self.editor.keep_portrait(&self.ctx, &self.doc, &name, i);
                    self.paint_at = now;
                }
                None
            }
            Action::Ship(s) => self.ship(s).unwrap_or_else(|e| Some(format!("It could not be done: {e}"))),
            Action::Roblox(a) => self.roblox(a),
            Action::Shooter(a) => {
                self.shooter_wish(a);
                None
            }
            Action::Unreal(crate::editor::unreal::Ask::Choose(what)) => choose_unreal(&self.window).and_then(|f| self.bring_unreal(&f, what)),
            Action::Unreal(crate::editor::unreal::Ask::Again(f, what)) => self.bring_unreal(&f, what),
            Action::Unreal(crate::editor::unreal::Ask::Listen(on)) => {
                if let Some(a) = &mut self.audio {
                    a.hear(self.editor.unreal.inside.as_ref().filter(|_| on).and_then(|l| l.heard()).map(|h| h.data.clone()));
                }
                None
            }
            Action::Unreal(crate::editor::unreal::Ask::Show(f)) => {
                if let Some(f) = f.parent() {
                    railshot_front::pc::show(&f.display().to_string());
                }
                None
            }
            Action::Do(n) => self.go(n, el)?,
            Action::AskFirst(n) => {
                if self.editor.ask_first(&mut self.doc, n.clone()) { None } else { self.go(n, el)? }
            }
        };
        if let Some(n) = note {
            self.note = Some((n, now));
            self.paint_at = now;
        }
        Ok(())
    }

    /// A picture from here, in frames that nobody sees.
    fn still(&mut self, view: View, exposure: f32) -> Result<Option<crate::render::Image>, String> {
        let time = self.time() as f32;
        let Some(r) = &mut self.renderer else { return Ok(None) };
        let window = !r.offscreen();
        if window {
            r.set_offscreen(true);
        }
        for _ in 0..r.frames_to_settle().clamp(3, 12) {
            r.render(&view, time, exposure)?;
        }
        if window {
            r.set_offscreen(false);
        }
        r.screenshot(false).map(Some)
    }

    /// Keep the last picture of this scene for the homepage.
    fn remember(&mut self, scene: &str) -> Result<(), String> {
        if let Some(r) = &mut self.renderer {
            let i = r.screenshot(false)?;
            self.editor.keep_scene(&self.ctx, scene, i);
        }
        Ok(())
    }

    /// The icon of the game is what the editor shows.
    fn take_icon(&mut self) -> Result<(), String> {
        let i = self.still(self.view(), self.exposure())?.ok_or("the graphics card is not ready")?;
        ship::keep_view(&self.doc.root, image::RgbaImage::from_raw(i.width, i.height, i.rgba).ok_or("there is no picture")?)
    }

    /// What the window for exporting asks for.
    fn ship(&mut self, s: Ship) -> Result<Option<String>, String> {
        self.paint_at = Instant::now();
        match s {
            Ship::Export => {
                let project = self.editor.before_export(&mut self.doc)?;
                self.editor.exporting(export::begin(&self.doc.root, &project)?);
            }
            Ship::Try => {
                self.editor.before_export(&mut self.doc)?;
                export::try_out(&self.doc.root, None)?;
            }
            Ship::ChooseIcon => {
                if let Some(f) = choose_picture(&self.window) {
                    ship::keep_icon_file(&self.doc.root, &f)?;
                    self.editor.new_icon();
                }
            }
            Ship::TakeIcon => {
                self.take_icon()?;
                self.editor.new_icon();
            }
            Ship::Show(folder) => railshot_front::pc::show(&folder.display().to_string()),
            Ship::Run(program) => export::start(&mut std::process::Command::new(program))?,
        }
        Ok(None)
    }

    /// A game or a project of Unreal begins to come in. The page shows how far it is.
    fn bring_unreal(&mut self, f: &Path, what: crate::editor::unreal::What) -> Option<String> {
        self.paint_at = Instant::now();
        self.editor.unreal.choose(f, &self.doc.root, what).err().map(|e| format!("It didn't work: {e}"))
    }

    /// What people ask for in the export window, on its side for Roblox.
    fn roblox(&mut self, a: crate::editor::roblox::Ask) -> Option<String> {
        use crate::editor::roblox::Ask;
        use crate::roblox::{publish, tools};
        self.paint_at = Instant::now();
        let said = match a {
            Ask::Choose => match choose_place(&self.window) {
                Some(f) => self.bring_place(&f),
                None => return None,
            },
            Ask::Export => tools::export(&mut self.doc, false, None).map(|(f, r)| {
                let words = format!("{} is ready, with {} parts and {} scripts", f.file_name().unwrap_or_default().to_string_lossy(), r.parts, r.scripts.len());
                self.editor.roblox.made = Some((f, r.notes));
                words
            }),
            Ask::Show => return self.editor.roblox.made.as_ref().and_then(|(f, _)| f.parent().map(|f| railshot_front::pc::show(&f.display().to_string()))).and(None),
            Ask::Studio => return self.editor.roblox.made.as_ref().map(|(f, _)| railshot_front::pc::show(&f.display().to_string())).and(None),
            Ask::Web(address) => {
                railshot_front::pc::show(address);
                return None;
            }
            Ask::Send { live } => match tools::to_send(&mut self.doc) {
                Ok((file, to, r)) => {
                    self.editor.roblox.made = Some((file.clone(), r.notes));
                    let (tell, hear) = std::sync::mpsc::channel();
                    self.editor.roblox.sending = Some(hear);
                    std::thread::spawn(move || tell.send(publish::send(&file, &to, live)));
                    return None;
                }
                Err(e) => Err(e),
            },
        };
        self.editor.roblox.said = Some(said.clone());
        Some(said.unwrap_or_else(|e| format!("It didn't work: {e}")))
    }
    /// A place from Roblox in the place of the open scene, unless there is something to lose.
    fn bring_place(&mut self, f: &Path) -> Result<String, String> {
        if self.doc.unsaved() {
            return Err("save the open scene first, or take its changes back".into());
        }
        let v = crate::roblox::tools::import(&mut self.doc, f, None)?;
        self.editor.arrive(&self.doc);
        let notes: Vec<String> = ["scripts_with_mistakes", "notes"].iter().flat_map(|k| v[*k].as_array().into_iter().flatten()).filter_map(|n| n.as_str().map(String::from)).collect();
        self.editor.roblox.brought = notes;
        Ok(format!("{} came along with {} objects and {} scripts. Save it to keep it", v["made"].as_str().unwrap_or("It"), v["objects"], v["scripts"].as_array().map_or(0, Vec::len)))
    }

    /// The settings of the game, for AI tools. What they give is changed first.
    fn game_settings(&mut self, el: &ActiveEventLoop, args: &Value) -> Result<Value, String> {
        let root = self.doc.root.clone();
        let mut v = json!(Project::of(&root, &self.doc.scene.name, &self.doc.file)?);
        let mut given = args.as_object().cloned().unwrap_or_default();
        let icon = given.remove("icon");
        let change = !given.is_empty();
        // A new name is also the name of the program, unless that was chosen.
        let follows = v["program"].as_str() == Some(&ship::file_name(v["name"].as_str().unwrap_or("")));
        if let (true, None, Some(n)) = (follows, given.get("program"), given.get("name").and_then(Value::as_str)) {
            given.insert("program".into(), json!(ship::file_name(n)));
        }
        merge(&mut v, Value::Object(given));
        let mut p: Project = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if change {
            p.save(&root)?;
        }
        match icon.as_ref().and_then(Value::as_str) {
            None => {}
            Some("symbol") => ship::drop_icon(&root)?,
            Some("view") => {
                let turn = self.need_turn()?;
                self.need_card()?;
                // The scene as it is now has to be on the card first.
                self.frame(true, el)?;
                self.take_icon()?;
                drop(turn);
            }
            Some(file) => ship::keep_icon_file(&root, &root.join(file))?,
        }
        if change || icon.is_some() {
            self.editor.new_icon();
        }
        let mut png = std::io::Cursor::new(vec![]);
        ship::icon(&root, &p)?.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let goes = match ship::parts(&root, &p) {
            Ok(a) => json!({ "scenes": a.scenes, "files": a.files.len(), "megabytes": (a.bytes as f64 / 1e5).round() / 10.0, "notes": a.notes }),
            Err(e) => json!({ "problem": e }),
        };
        Ok(json!({ "settings": p, "icon": if ship::own_icon(&root).is_some() { "own picture" } else { "symbol" }, "goes_along": goes, "png": base64::prelude::BASE64_STANDARD.encode(png.into_inner()) }))
    }

    /// Put the game in front of the person, because they asked for it.
    fn open_game(&mut self, args: &Value) -> Result<Value, String> {
        if let Some(scene) = args["scene"].as_str().filter(|s| *s != self.doc.file) {
            self.answer_open(&json!({ "name": scene }))?;
        }
        match args["as"].as_str().unwrap_or("game") {
            "editor" => {
                self.stop_play();
                self.set_hidden(false)?;
                self.editor.go_to(Desk::Scene);
                Ok(json!({ "opened": "editor", "scene": self.doc.file }))
            }
            "game" => {
                if self.doc.unsaved() {
                    return Err("the open scene has unsaved changes. Use save_scene first".into());
                }
                let scene = args["scene"].as_str();
                export::try_out(&self.doc.root, scene)?;
                Ok(json!({ "opened": "game", "note": "It runs in a window of its own on the person's screen. Escape opens its menu with Quit" }))
            }
            "exported" => {
                let p = Project::of(&self.doc.root, &self.doc.scene.name, &self.doc.file)?;
                let f = ship::made(&self.doc.root, &p).ok_or("the game hasn't been exported yet. Use export_game first")?;
                export::start(&mut std::process::Command::new(&f))?;
                Ok(json!({ "opened": f }))
            }
            o => Err(format!("'{o}' is not game, editor or exported")),
        }
    }

    /// What had to wait until the person decided about their changes.
    fn go(&mut self, n: Next, el: &ActiveEventLoop) -> Result<Option<String>, String> {
        let mut note = None;
        match n {
            // The editor does this by itself.
            Next::Sound(_) | Next::Menu(_) => {}
            Next::Saved(slot) => match self.load_game(&slot) {
                Ok(()) => self.capture(self.takes_mouse()),
                Err(e) => note = Some(e),
            },
            Next::Close => {
                self.remember_last();
                self.quit = true;
                el.exit();
            }
            Next::Want(Want::Scene { name, play }) => {
                if name != self.doc.file || self.doc.unsaved() {
                    note = match self.doc.load(&name) {
                        Ok(w) => (!w.is_empty()).then(|| w.join(". ")),
                        Err(e) => return Ok(Some(e)),
                    };
                    self.editor.arrive(&self.doc);
                }
                self.play_soon |= play;
            }
            Next::Want(Want::Game { id, play, plain }) => match self.doc.start_game(id, None, None, None) {
                Ok(starter) => {
                    self.look_from(starter);
                    if plain {
                        self.doc.scene.environment.real_materials = false;
                    }
                    if !play {
                        note = Some(format!("{}. Save it to keep it", starter.about));
                    }
                    self.play_soon |= play;
                }
                Err(e) => note = Some(e),
            },
            // The editor has done these already.
            Next::Want(Want::Play | Want::Export { .. } | Want::BringMotion | Want::BringRoblox) | Next::Map(_) => {}
            Next::Want(Want::NewCharacter) => note = {
                self.editor.go_to(Desk::Characters);
                self.editor.meet();
                None
            },
            Next::Want(Want::Import(path)) => note = Some(self.editor.bring_in(&mut self.doc, &path)),
            Next::Want(Want::Project(folder)) => {
                let own = std::env::current_exe().map_err(|e| e.to_string())?;
                match std::process::Command::new(own).arg("--program").arg("--root").arg(&folder).spawn() {
                    Ok(_) => {
                        self.editor.gone_to(&folder);
                        self.quit = true;
                        el.exit();
                    }
                    Err(e) => note = Some(format!("The other project could not be opened: {e}")),
                }
            }
        }
        Ok(note)
    }

    // Benchmark

    /// Start the benchmark in the queue once nothing else would spoil it.
    fn move_up(&mut self, now: Instant) {
        let Some(q) = &mut self.queue else { return };
        let waited = now - q.since;
        let patience = if q.reply.is_some() { LONGEST_QUEUE } else { LONGEST_QUEUE_ALONE };
        // Whoever looks at the window has chosen this moment. The numbers of the PC take a moment to come in.
        let quiet = !self.hidden || Load::now().map_or(waited > Duration::from_secs(6), |l| l.quiet());
        if quiet || waited > patience && q.reply.is_none() {
            if q.line.ready() {
                let Some(q) = self.queue.take() else { return };
                return self.start_bench(q);
            }
        } else {
            // Nobody else has to wait for a measurement that can't begin.
            q.line = Measuring::default();
        }
        if waited > patience
            && let Some(Queue { reply: Some(reply), .. }) = self.queue.take_if(|q| q.reply.is_some())
        {
            let why = if quiet { "other tests were being measured" } else { "other programs on this PC are using the graphics card, which would spoil the numbers" };
            let _ = reply.send(Err(format!("no measurement was made: {why} for {} s. Go on with something else and try again later", waited.as_secs())));
        }
    }

    fn start_bench(&mut self, q: Queue) {
        let Queue { seconds, reply, line: alone, .. } = q;
        if let Err(e) = self.need_card() {
            match reply {
                Some(r) => drop(r.send(Err(e))),
                None => {
                    eprintln!("{e}");
                    self.quit = true;
                }
            }
            return;
        }
        if let Some(r) = &mut self.renderer {
            r.hurry();
        }
        let was_playing = self.play.is_some();
        self.start_play(&Way::default());
        if let Some(p) = &self.play {
            // A title screen would keep the game still.
            p.game_mut().world.menus.close();
        }
        self.capture(false);
        self.bench = Some(Bench { seconds, age: 0.0, perf: Perf::new(1000.0), was_playing, reply, alone });
        self.set_pace();
    }

    /// The same trip through the room every time, so that runs can be compared.
    fn route(&self, age: f32) -> View {
        let (low, high) = self.doc.room();
        let inside = high - low;
        let spawn = Vec3::from(self.doc.scene.spawn);
        let (centre, reach) = if inside.x < 500.0 && inside.z < 500.0 {
            ((low + high) * 0.5, inside * 0.3)
        } else {
            (spawn, Vec3::splat(6.0))
        };
        let bench = self.bench.as_ref().map_or(10.0, |b| b.seconds);
        let turn = (age - WARM_UP).max(0.0) / bench * std::f32::consts::TAU;
        let eye = Vec3::new(centre.x + turn.sin() * reach.x, spawn.y + 1.65, centre.z + turn.cos() * reach.z);
        View {
            eye,
            rot: Quat::from_rotation_y(turn + 0.5 * (turn * 3.0).sin()) * Quat::from_rotation_x(0.08 * (turn * 2.0).cos()),
            fov: BENCH_FOV.to_radians(),
        }
    }

    fn bench_frame(&mut self, real: f32, cpu: f32, drawn: bool) {
        let Some(b) = &mut self.bench else { return };
        // A long frame while things load is not a reason to start counting sooner.
        b.age += if b.age < WARM_UP { real.min(0.02) } else { real };
        if b.age > WARM_UP && drawn {
            b.perf.add(real, cpu);
        }
        if b.age < WARM_UP + b.seconds {
            return;
        }
        let Some(b) = self.bench.take() else { return };
        let report = self.report(b.perf.stats(), b.perf.slowest(8));
        self.set_pace();
        match b.reply {
            Some(reply) => {
                if !b.was_playing {
                    self.stop_play();
                }
                let _ = reply.send(report);
            }
            None => {
                match report {
                    Ok(r) => println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default()),
                    Err(e) => eprintln!("{e}"),
                }
                self.quit = true;
            }
        }
    }

    fn report(&self, stats: Stats, slowest: Vec<[f32; 2]>) -> Result<Value, String> {
        if stats.frames == 0 {
            return Err("no frames were drawn. The window may be minimised or covered".into());
        }
        let mut report = json!({
            "time": utc_now(),
            "scene": self.doc.file,
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
            "window": self.window_state(),
            "fullscreen": self.window.fullscreen().is_some(),
            "msaa": self.renderer.as_ref().map(|r| r.options.msaa),
            "latency": self.renderer.as_ref().map(|r| r.options.latency),
            "other_programs": Load::now().map(|l| json!({ "graphics_card_percent": l.others_percent.round(), "processor_with_this_percent": l.processor_percent.round() })),
            "results": stats,
            "slowest_frames_second_and_ms": slowest,
        });
        merge(&mut report, self.picture());
        let folder = self.doc.root.join("reports");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let name = format!("bench-{}.json", utc_now().replace([':', '-'], ""));
        std::fs::write(folder.join(&name), serde_json::to_string_pretty(&report).unwrap_or_default()).map_err(|e| e.to_string())?;
        report["saved_as"] = json!(format!("reports/{name}"));
        Ok(report)
    }

    fn picture(&self) -> Value {
        let Some(r) = &self.renderer else { return json!({}) };
        let g = r.gpu_times;
        let (w, h) = r.size();
        json!({
            "graphics_card": r.adapter_name,
            "backend": r.backend,
            "present_mode": r.present_mode(),
            "width": w,
            "height": h,
            "quality": r.options.quality,
            "upscale": r.options.upscale,
            "dlss": match r.dlss() {
                None => r.dlss_problem(),
                Some(true) if r.dlss_starting() => "starting",
                Some(true) if r.options.upscale != Upscale::Off => "on",
                Some(true) => "on, once upscaling is on",
                Some(false) => "off",
            },
            "reflex": r.reflex().map_or(json!("not possible here"), |m| json!(m)),
            "input_delay": r.delay(),
            "ray_tracing": if !r.can_trace() { "not possible here" } else if r.options.rays { "on" } else { "off" },
            "drawn_at": r.drawn_size(),
            "gpu_ms": { "effects": g.effects, "scene": g.scene, "upscale": g.upscale, "bloom": g.bloom, "finish": g.finish, "figures": g.figures, "shadows": g.shadows, "total": g.total() },
            "draw_calls": r.draw_calls,
            "triangles": r.triangles,
            "triangles_in_view": r.drawn().0,
            "draw_calls_in_view": r.drawn().1,
        })
    }

    // Requests from AI tools

    fn player(&self) -> Value {
        self.play.as_ref().map_or(Value::Null, |p| {
            let p = &p.game().player;
            json!({
                "kind": p.settings.kind,
                "feet": round(p.feet()),
                "yaw": p.yaw.to_degrees().round(),
                "pitch": p.pitch.to_degrees().round(),
                "on_ground": p.grounded(),
                "speed": p.speed(),
            })
        })
    }

    fn window_state(&self) -> &str {
        if self.hidden { "hidden" } else { "open" }
    }

    fn status(&self) -> Value {
        json!({
            "test": self.name,
            "about": self.run.as_ref().map(|r| r.entry.about.as_str()),
            "doing": self.doing(),
            "window": self.window_state(),
            "mode": if self.play.is_some() { "play" } else { "edit" },
            "scene": self.doc.scene.name,
            "scene_file": self.doc.file,
            "scenes": self.doc.scenes(),
            "objects": self.doc.scene.objects.len(),
            "unsaved_changes": self.doc.unsaved(),
            "selected": self.doc.selected,
            "player": self.player(),
            "camera": { "eye": round(self.view().eye), "looks_towards": round(self.view().rot * Vec3::NEG_Z) },
            "models": self.doc.model_files(),
            "elements": self.doc.style.elements,
        })
    }

    fn request(&mut self, el: &ActiveEventLoop, r: Request) {
        if !matches!(r.command.as_str(), "glance" | "show" | "hide" | "quit") {
            self.last_asked = Instant::now();
            if let Some(run) = &mut self.run {
                // The homepage shows who is at work. That needs no file written for every single thing.
                let now = crate::runs::clock();
                run.change(|e| if now.saturating_sub(e.worked) > 20_000 { e.worked = now });
            }
            if let Some(words) = in_words(&r.command, &r.args) {
                self.recent.truncate(5);
                self.recent.push_front((self.last_asked, words));
            }
        }
        let mut r = r;
        if crate::simready::tools::knows(&r.command) {
            let proxy = self.proxy.clone();
            match crate::simready::tools::first(r, move |r| drop(proxy.send_event(Wake::Request(r)))) {
                Some(ready) => r = ready,
                None => return,
            }
        }
        if crate::studio::tools::knows(&r.command) {
            return crate::studio::tools::request(&mut self.doc, &mut self.editor.studio, r);
        }
        if crate::menu::tools::knows(&r.command) {
            let done = crate::menu::tools::answer(&mut self.doc, self.play.as_mut(), &r.command, &r.args);
            (self.last_hud, self.paint_at) = (None, Instant::now());
            let done = done.map(|(v, open)| {
                self.editor.forget_menus();
                if let Some(name) = open {
                    if !name.is_empty() && self.doc.menu_desk.name != name {
                        let _ = self.editor.open_menu(&mut self.doc, crate::editor::menus::Go::Open(name));
                    }
                    self.editor.go_to(Desk::Menus);
                }
                v
            });
            return drop(r.reply.send(done));
        }
        if crate::menu::badge::tools::knows(&r.command) {
            let done = crate::menu::badge::tools::answer(&mut self.doc, self.play.as_mut(), &r.command, &r.args);
            (self.last_hud, self.paint_at) = (None, Instant::now());
            return drop(r.reply.send(done));
        }
        if crate::roblox::tools::knows(&r.command) {
            let before = self.doc.file.clone();
            let done = crate::roblox::tools::answer(&mut self.doc, self.play.as_mut(), &r.command, &r.args).map(|mut v| {
                if r.command == "import_roblox" {
                    self.stop_play();
                    self.editor.arrive(&self.doc);
                } else if let (Some(p), true) = (&mut self.play, matches!(r.command.as_str(), "write_roblox_script" | "use_roblox_scripts") && before == self.doc.file && self.doc.scene.roblox.is_some()) {
                    p.rebuild(&self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
                    merge(&mut v, json!({ "scripts_started_again": true }));
                }
                v
            });
            (self.last_hud, self.paint_at) = (None, Instant::now());
            return drop(r.reply.send(done));
        }
        if r.command == "look_at_unreal_assets" {
            match crate::unreal::tools::look(&self.editor.unreal, &r.args) {
                Ok(paint) => drop(std::thread::spawn(move || r.reply.send(paint()))),
                Err(e) => drop(r.reply.send(Err(e))),
            }
            return;
        }
        if crate::unreal::tools::knows(&r.command) {
            self.paint_at = Instant::now();
            return drop(r.reply.send(crate::unreal::tools::answer(&mut self.editor.unreal, &mut self.doc, &r.command, &r.args)));
        }
        if r.command == "publish_roblox" {
            let live = r.args["for_players"] == true;
            match crate::roblox::tools::to_send(&mut self.doc) {
                Ok((file, to, _)) => drop(std::thread::spawn(move || r.reply.send(crate::roblox::publish::send(&file, &to, live)))),
                Err(e) => drop(r.reply.send(Err(e))),
            }
            return;
        }
        if r.command == "make_clip" {
            return self.make_clip(r);
        }
        if r.command == "clothes_guide" {
            // Asking Blender for its version can take a few seconds.
            return drop(std::thread::spawn(move || r.reply.send(Ok(json!({ "blender": crate::blender::state(), "guide": crate::blender::guide() })))));
        }
        if r.command == "make_clothes" {
            // Blender works beside everything else, and then this is asked again to put the piece on.
            let (root, proxy, a) = (self.doc.root.clone(), self.proxy.clone(), r.args);
            std::thread::spawn(move || {
                let word = |k: &str| a[k].as_str();
                let name = word("name").unwrap_or("");
                let made = crate::blender::script(&root, name, word("script"), word("start_from")).and_then(|s| crate::blender::make(&root, name, &s, word("blender")));
                match made {
                    Ok(made) => {
                        let args = json!({ "name": name, "on": a["wear_on"], "made": made });
                        let _ = proxy.send_event(Wake::Request(Request { command: "wear_clothes".into(), args, reply: r.reply }));
                    }
                    Err(e) => drop(r.reply.send(Err(e))),
                }
            });
            return;
        }
        if r.command == "export_game" {
            // Nobody has to wait for it but who asked.
            let begun = if self.doc.unsaved() {
                Err("the open scene has unsaved changes. Use save_scene first".into())
            } else {
                Project::of(&self.doc.root, &self.doc.scene.name, &self.doc.file).and_then(|mut p| p.save(&self.doc.root).map(|()| p)).and_then(|p| export::begin(&self.doc.root, &p))
            };
            match begun {
                Ok((_, get)) => drop(std::thread::spawn(move || {
                    let made = get.recv().unwrap_or(Err("something went wrong while the game was made".into()));
                    let _ = r.reply.send(made.map(|m| json!(m)));
                })),
                Err(e) => drop(r.reply.send(Err(e))),
            }
            return;
        }
        if let Some(done) = self.answer_shooter(&r.command, &r.args) {
            return drop(r.reply.send(done));
        }
        // These two answer later.
        match r.command.as_str() {
            "benchmark" => {
                if self.bench.is_some() || self.queue.is_some() {
                    return drop(r.reply.send(Err("a benchmark is already running".into())));
                }
                let seconds = r.args["seconds"].as_f64().unwrap_or(8.0).clamp(1.0, 60.0) as f32;
                self.queue = Some(Queue { seconds, since: Instant::now(), line: Measuring::default(), reply: Some(r.reply) });
                return;
            }
            "walk" => {
                if self.walk.is_some() || self.bench.is_some() {
                    return drop(r.reply.send(Err("the engine is busy with a walk or a benchmark".into())));
                }
                if self.play.is_none() {
                    self.start_play(&Way::default());
                }
                if self.play.as_ref().is_some_and(|p| p.game().world.menus.pauses()) {
                    return drop(r.reply.send(Err("a menu is open, and the game stands still behind it. press_menu shows what can be pressed".into())));
                }
                let n = |k: &str| r.args[k].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
                if let Some(p) = &self.play {
                    let p = &mut p.game_mut().player;
                    p.turn(n("yaw").map_or(p.yaw, f32::to_radians), n("pitch").map_or(p.pitch, f32::to_radians));
                }
                if let (Some(x), Some(y)) = (r.args["mouse"][0].as_f64(), r.args["mouse"][1].as_f64()) {
                    self.pointer = Vec2::new(x as f32, y as f32).clamp(Vec2::ZERO, Vec2::ONE);
                }
                let keys: Vec<String> = r.args["keys"].as_array().map(|k| k.iter().filter_map(|k| Some(k.as_str()?.to_lowercase())).collect()).unwrap_or_default();
                let input = Input {
                    walk: Vec2::new(n("right").unwrap_or(0.0), n("forward").unwrap_or(0.0)).clamp_length_max(1.0),
                    run: r.args["run"] == true,
                    jump: r.args["jump"] == true,
                    let_go: false,
                    hold: r.args["jump"] == true,
                    ..Default::default()
                };
                let left = n("seconds").unwrap_or(1.0).clamp(0.0, 30.0);
                if r.args["exact"] == true {
                    let result = self.step_exactly(el, input, &keys, left);
                    let _ = r.reply.send(result);
                    return;
                }
                self.still = None;
                self.walk = Some(Walk { input, left, keys, reply: r.reply });
                return;
            }
            _ => {}
        }
        let result = self.answer(el, &r.command, &r.args);
        let _ = r.reply.send(result);
    }

    /// Moves the game on by exactly this time, and lets it stand still until it is asked again.
    fn step_exactly(&mut self, el: &ActiveEventLoop, input: Input, keys: &[String], seconds: f32) -> Result<Value, String> {
        let time = self.time();
        self.still = Some(time + seconds as f64);
        let press = |s: &Self, down: bool| {
            if let Some(p) = &s.play {
                keys.iter().for_each(|k| p.game_mut().world.input.press(k, down));
            }
        };
        press(self, true);
        // What a tool holds down counts like the keys of a player.
        let held = if keys.is_empty() { Input::default() } else { self.moves(0.0) };
        let input = Input { jump: input.jump || held.jump, hold: input.hold || held.hold, crouch: held.crouch, dash: held.dash, ..input };
        let steps = (seconds * 60.0).ceil().max(1.0);
        for i in 0..steps as usize {
            self.advance(Instant::now(), seconds / steps, Input { jump: input.jump && i == 0, dash: input.dash && i == 0, ..input }, el)?;
        }
        press(self, false);
        let mut result = self.player();
        merge(&mut result, self.log(20));
        Ok(result)
    }

    fn answer_open(&mut self, args: &Value) -> Result<Value, String> {
        if self.doc.unsaved() && args["discard_changes"] != true {
            return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
        }
        let warnings = self.doc.load(args["name"].as_str().ok_or("'name' is needed")?)?;
        if self.play.is_some() {
            self.start_play(&Way::default());
        }
        Ok(json!({ "opened": self.doc.file, "objects": self.doc.scene.objects.len(), "warnings": warnings }))
    }

    fn answer(&mut self, el: &ActiveEventLoop, command: &str, args: &Value) -> Result<Value, String> {
        let text = |k: &str| args[k].as_str().ok_or(format!("'{k}' is needed"));
        let id = |v: &Value| v.as_u64().and_then(|v| u32::try_from(v).ok()).ok_or("an object id is needed".to_string());
        match command {
            "status" => Ok(self.status()),
            "scene" => {
                let find = args["find"].as_str().unwrap_or("").to_lowercase();
                let objects: Vec<Value> = self
                    .doc
                    .scene
                    .objects
                    .iter()
                    .filter(|o| find.is_empty() || o.name.to_lowercase().contains(&find))
                    .map(|o| {
                        if args["details"] == true {
                            json!(o)
                        } else {
                            json!({ "id": o.id, "name": o.name, "shape": o.shape, "material": o.material, "position": o.position, "size": o.size })
                        }
                    })
                    .collect();
                let s = &self.doc.scene;
                let (low, high) = self.doc.room();
                Ok(json!({
                    "name": s.name, "file": self.doc.file, "spawn": s.spawn, "spawn_yaw": s.spawn_yaw,
                    "room_inside": { "min": low.to_array(), "max": high.to_array() },
                    "player": s.player, "sound": s.sound, "menus": s.menus, "scripts": s.scripts, "environment": s.environment, "objects": objects, "feet": s.feet,
                    "cutscenes": if args["details"] == true { json!(s.cutscenes) } else { json!(s.cutscenes.iter().map(|c| json!({ "name": c.name, "seconds": c.seconds, "start": c.start })).collect::<Vec<_>>()) },
                    "land": s.land.as_ref().map(|l| l.describe()), "load_distance": s.load_distance,
                }))
            }
            "object" => {
                let id = id(&args["id"])?;
                Ok(json!(self.doc.scene.get(id).ok_or(format!("there is no object with the id {id}"))?))
            }
            "apply" => {
                let ops = args["ops"].as_array().ok_or("'ops' must be a list")?;
                let ops = &ops.iter().map(|op| self.doc.resolve(op)).collect::<Result<Vec<_>, _>>()?;
                self.doc.load_for(ops)?;
                let done = self.doc.edit(|scene, library| {
                    ops.iter()
                        .enumerate()
                        .map(|(i, op)| doc::apply(scene, op, library).map_err(|e| format!("change {}: {e}. Nothing was changed", i + 1)))
                        .collect::<Result<Vec<_>, _>>()
                })?;
                Ok(json!({ "done": done, "objects": self.doc.scene.objects.len() }))
            }
            "select" => {
                self.doc.selected = match &args["id"] {
                    Value::Null => None,
                    v => Some(id(v)?).filter(|i| self.doc.scene.get(*i).is_some()),
                };
                Ok(json!({ "selected": self.doc.selected }))
            }
            "save" => {
                self.doc.commit();
                let before = self.doc.saved().cloned();
                let mut done = json!({ "saved": self.doc.save(args["name"].as_str())? });
                if let Some(clip) = self.clip_of_save(before, args) {
                    done["clip"] = clip;
                }
                Ok(done)
            }
            "open" => self.answer_open(args),
            "game_settings" => self.game_settings(el, args),
            "open_game" => self.open_game(args),
            "undo" => Ok(json!({ "undone": self.doc.undo() })),
            "redo" => Ok(json!({ "redone": self.doc.redo() })),
            "play" if self.doc.scene.shooter.is_some() && args["plain"] != true => self.ask_shooter("open_shooter", &json!({})),
            "play" => {
                let way = Way {
                    at: (!args["at"].is_null()).then(|| doc::spot_of(&args["at"], "at", &self.doc.scene)).transpose()?.map(|v| v.to_array()),
                    yaw: args["yaw"].as_f64().map(|v| v as f32),
                    ..Default::default()
                };
                self.start_play(&way);
                Ok(self.status())
            }
            "stop" => {
                self.stop_play();
                Ok(self.status())
            }
            "camera" => {
                let point = |k: &str| -> Result<Option<Vec3>, String> {
                    if args[k].is_null() {
                        return Ok(None);
                    }
                    let v: [f32; 3] = serde_json::from_value(args[k].clone()).map_err(|_| format!("'{k}' must be three numbers"))?;
                    Ok(Some(v.into()))
                };
                let (eye, target) = (point("eye")?, point("target")?);
                if let Some(e) = eye {
                    self.editor.eye = e;
                }
                if let Some(t) = target {
                    self.editor.look_at(t);
                }
                if !args["object"].is_null() {
                    let o = self.doc.scene.get(id(&args["object"])?).cloned().ok_or("there is no such object")?;
                    self.editor.focus(&o);
                }
                if let Some(p) = &self.play {
                    let p = &mut p.game_mut().player;
                    p.place(self.editor.eye - Vec3::Y * p.settings.height * 0.9167);
                    p.turn(self.editor.yaw, self.editor.pitch);
                }
                Ok(json!({ "eye": round(self.view().eye), "looks_towards": round(self.view().rot * Vec3::NEG_Z) }))
            }
            "performance" => {
                let turn = self.need_turn()?;
                self.need_card()?;
                drop(turn);
                let mut v = if self.hidden {
                    json!({ "window": "hidden", "note": "nothing is drawn without a window, so there are no live numbers. Use run_benchmark" })
                } else {
                    json!({ "window": "open", "recent": self.perf.stats(), "frame_limit": self.cap() })
                };
                merge(&mut v, self.picture());
                // How much of an open world is here right now.
                if let Some(p) = self.play.as_ref() {
                    let (here, all) = p.game().world.awake();
                    merge(&mut v, json!({ "objects_awake": here, "objects": all }));
                }
                Ok(v)
            }
            "screenshot" => {
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                self.last_hud = None;
                self.with_editor = args["with_interface"] == true;
                if let Some(r) = &mut self.renderer {
                    r.hurry();
                    // For checks on computers without a graphics card, where bounced light takes minutes.
                    r.in_passing = args["quick"] == true;
                }
                self.frame(true, el)?;
                // Reflections use the picture before, so there has to be one.
                self.frame(true, el)?;
                // Upscaling needs several frames, during which nothing in the game may move.
                let (view, time, exposure) = (self.view(), self.time() as f32, self.exposure());
                let renderer = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
                let frames = if args["as_is"] == true { 0 } else { renderer.frames_to_settle() };
                // For checking upscaling: the camera slides to this place at so many metres a second, at 120 frames a second.
                let slide = args["sliding"].as_f64().unwrap_or(0.0) as f32 / 120.0;
                for i in (0..frames).rev() {
                    let view = View { eye: view.eye - view.rot * Vec3::X * slide * i as f32, ..view };
                    renderer.render(&view, time, exposure)?;
                }
                let ui = args["with_interface"].as_bool().unwrap_or(false);
                let image = renderer.screenshot(ui)?;
                self.end_turn(turn, began);
                answer_picture(&self.doc.root, image, args)
            }
            "preview_effect" | "preview_skin" => {
                if self.play.is_some() || self.bench.is_some() {
                    return Err("stop playing first".into());
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                // The renderer has to know about models before it can show anything.
                self.sync();
                let r = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
                let window = !r.offscreen();
                r.set_offscreen(true);
                let made = if command == "preview_effect" {
                    crate::vfx::tools::preview(&mut self.doc, r, args)
                } else {
                    // Models that this loads are given to the renderer again with the next frame.
                    self.seen.0 = 0;
                    crate::arms::tools::preview(&mut self.doc, r, args)
                };
                if window {
                    r.set_offscreen(false);
                }
                // The open scene comes back with the next frame.
                (self.seen.1, self.lit) = (0, 0);
                self.end_turn(turn, began);
                let (image, mut about) = made?;
                merge(&mut about, json!({ "width": image.width, "height": image.height, "png": base64::prelude::BASE64_STANDARD.encode(image.png()?) }));
                Ok(about)
            }
            command if crate::arms::tools::knows(command) => crate::arms::tools::answer(&mut self.doc, command, args),
            "preview_motion" => {
                if self.play.is_some() || self.bench.is_some() {
                    return Err("stop playing first".into());
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                // The renderer has to know about models before it can show anything.
                self.sync();
                let r = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
                let window = !r.offscreen();
                r.set_offscreen(true);
                let made = crate::motion::tools::preview(&mut self.doc, r, args);
                if window {
                    r.set_offscreen(false);
                }
                // The open scene and its models come back with the next frame.
                self.seen = (0, 0);
                self.lit = 0;
                self.end_turn(turn, began);
                let (image, mut about) = made?;
                merge(&mut about, json!({ "width": image.width, "height": image.height, "png": base64::prelude::BASE64_STANDARD.encode(image.png()?) }));
                Ok(about)
            }
            "look_at_asset" => {
                if self.play.is_some() || self.bench.is_some() {
                    return Err("stop playing first".into());
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                self.sync();
                let r = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
                let window = !r.offscreen();
                r.set_offscreen(true);
                let made = crate::simready::tools::show(&mut self.doc, r, args);
                if window {
                    r.set_offscreen(false);
                }
                // Only the one on the open page stays.
                let on_stage = self.editor.stage().map(|s| s.model().to_string());
                Rc::make_mut(&mut self.doc.library).models.retain(|m| !m.0.starts_with(crate::simready::PREFIX) || Some(&m.0) == on_stage.as_ref());
                self.doc.assets_revision += 1;
                (self.seen.1, self.lit) = (0, 0);
                self.end_turn(turn, began);
                let (image, mut about) = made?;
                merge(&mut about, json!({ "width": image.width, "height": image.height, "png": base64::prelude::BASE64_STANDARD.encode(image.png()?) }));
                Ok(about)
            }
            command if crate::motion::tools::knows(command) => crate::motion::tools::answer(&mut self.doc, command, args),
            "add_asset" => crate::simready::tools::add(&mut self.doc, args),
            command if crate::vfx::tools::knows(command) => crate::vfx::tools::answer(&mut self.doc, command, args),
            "scripts" => {
                let used = |name: &str| {
                    let s = &self.doc.scene;
                    let objects: Vec<u32> = s.objects.iter().filter(|o| o.script.as_deref() == Some(name)).map(|o| o.id).collect();
                    json!({ "name": name, "runs_for_the_scene": s.scripts.iter().any(|x| x == name), "on_objects": objects })
                };
                Ok(json!({ "scripts": self.doc.script_files().iter().map(|n| used(n)).collect::<Vec<_>>() }))
            }
            "discord" => {
                if args.as_object().is_some_and(|a| !a.is_empty()) {
                    let mut now = serde_json::to_value(&self.doc.discord).map_err(|e| e.to_string())?;
                    merge(&mut now, args.clone());
                    let new = serde_json::from_value::<discord::Settings>(now).map_err(|e| e.to_string())?.checked()?;
                    new.save(&self.doc.root)?;
                    self.doc.discord = new;
                }
                let state = self.discord.as_ref().map(Discord::state).unwrap_or_default();
                let since = 0;
                Ok(json!({
                    "settings": self.doc.discord, "connection": state,
                    "would_show": self.play.as_ref().map(|p| p.game().world.discord.activity(&self.doc.discord, &self.doc.scene.name, since)),
                    "note": "Discord is only told while a person plays in the open window",
                }))
            }
            "controls" => {
                if args.as_object().is_some_and(|a| !a.is_empty()) {
                    let new = self.store.usual().changed(args)?;
                    new.save(&self.doc.root)?;
                    self.store.set_usual(new);
                }
                let c = self.store.usual();
                Ok(json!({ "controls": c, "gamepad_buttons": crate::controls::PAD.iter().map(|p| json!([p.0, p.1[0]])).collect::<Vec<_>>(),
                    "gamepad": self.held.name, "changed_by_player": self.store.has_own_buttons() }))
            }
            "saves" => Ok(json!({ "saves": self.store.list(), "note": "Engines without a window have saved games of their own, apart from the person's" })),
            "save_game" => {
                let slot = text("slot")?.to_lowercase();
                self.save_game(&slot, args["label"].as_str().unwrap_or(""))?;
                self.store.finish()?;
                let mut done = json!({ "saved": slot });
                merge(&mut done, self.log(5));
                Ok(done)
            }
            "load_game" => {
                self.load_game(text("slot")?)?;
                let mut done = json!({ "scene": self.doc.file, "player": self.player() });
                merge(&mut done, self.log(20));
                Ok(done)
            }
            "delete_save" => Ok(json!({ "deleted": self.store.delete(text("slot")?)? })),
            "blocks" => {
                let mut themes: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
                for b in crate::kit::all().filter(|b| !b.theme.is_empty() && args["theme"].as_str().is_none_or(|t| t == b.theme)) {
                    themes.entry(b.theme).or_default().push(json!(format!("{}: {}", b.name, b.about)));
                }
                Ok(json!(themes))
            }
            "weapons" => Ok(crate::arms::list()),
            "starters" => Ok(json!(crate::starters::ALL.iter().map(|s| json!({ "game": s.name, "about": s.about, "style": s.style })).collect::<Vec<_>>())),
            "start_game" => {
                if self.doc.unsaved() && args["discard_changes"] != true {
                    return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
                }
                let starter = self.doc.start_game(text("game")?, args["style"].as_str(), args["title"].as_str(), args["name"].as_str())?;
                // Unless it is said, it is as the person has it for new games.
                if !args["realistic_materials"].as_bool().unwrap_or_else(|| railshot_front::pc::Settings::load().realistic) {
                    self.doc.scene.environment.real_materials = false;
                }
                self.stop_play();
                self.look_from(starter);
                Ok(json!({ "made": self.doc.scene.name, "scene": self.doc.file, "objects": self.doc.scene.objects.len(), "how_it_plays": starter.about,
                    "next": "Look with take_screenshot, test with play and walk, change it with change_scene, and keep it with save_scene" }))
            }
            "cutscene_guide" => Ok(json!({ "guide": crate::cutscene::GUIDE })),
            "look_at_cutscene" => {
                let name = text("name")?;
                let cut = self.doc.scene.cutscenes.iter().find(|c| c.name == name).cloned().ok_or(format!("there is no cutscene '{name}' in this scene"))?;
                if self.play.is_some() {
                    return Err("stop the game first".into());
                }
                let mut times: Vec<f32> = args["times"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|t| t as f32).filter(|t| t.is_finite()).take(12).collect();
                if times.is_empty() {
                    times = (0..6).map(|i| cut.seconds * (i as f32 + 0.5) / 6.0).collect();
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                self.film = Preview::new(&self.doc.scene, self.doc.library.clone(), name);
                let sheet = self.moments(&times, el);
                (self.film, self.film_time) = (None, None);
                self.seen.1 = 0;
                self.end_turn(turn, began);
                let (sheet, seen) = sheet?;
                Ok(json!({ "cutscene": name, "seconds": cut.seconds, "moments": seen, "notes": cut.troubles(&self.doc.scene, &self.doc.library),
                    "width": sheet.width, "height": sheet.height, "png": base64::prelude::BASE64_STANDARD.encode(sheet.png()?) }))
            }
            "plan_guide" => Ok(json!({ "guide": crate::plan::guide() })),
            "lanes_guide" => Ok(json!({ "guide": crate::lanes::rules::guide(), "match": crate::lanes::change::summary(&self.doc.scene) })),
            "script_guide" => Ok(json!({ "guide": script::guide() })),
            "read_script" => {
                let source = script::source(&self.doc.scripts(), text("name")?)?;
                Ok(json!({ "source": source }))
            }
            "write_script" => {
                let (name, source) = (text("name")?, text("source")?);
                let file = script::path(&self.doc.scripts(), name)?;
                script::check(name, source).map_err(|e| format!("{e}. Nothing was saved"))?;
                std::fs::create_dir_all(self.doc.scripts()).map_err(|e| e.to_string())?;
                std::fs::write(&file, source).map_err(|e| e.to_string())?;
                let mut done = json!({ "saved": format!("scripts/{name}.luau") });
                if let Some(p) = &mut self.play {
                    p.rebuild(&self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
                    merge(&mut done, json!({ "scripts_started_again": true }));
                    merge(&mut done, self.log(20));
                }
                Ok(done)
            }
            "log" => {
                if self.play.is_none() {
                    return Err("nothing is playing. Call play first".into());
                }
                Ok(self.log(args["lines"].as_u64().unwrap_or(50).min(500) as usize))
            }
            "run_code" => {
                let Some(p) = &mut self.play else { return Err("nothing is playing. Call play first".into()) };
                let value = p.run(text("code")?)?;
                let mut done = json!({ "value": value });
                merge(&mut done, self.log(10));
                Ok(done)
            }
            "enemies" => crate::foes::now(self.play.as_mut().ok_or("nothing is playing. Call play first")?),
            "find_way" => {
                if self.play.is_none() {
                    self.start_play(&Way::default());
                }
                crate::foes::way(self.play.as_mut().ok_or("the game did not start")?, args)
            }
            "styles" => {
                let list: Vec<Value> = self.doc.graphics_styles().iter().map(|(n, about)| json!({ "name": n, "looks_like": about })).collect();
                let mut v = json!({ "styles": list });
                if args["settings"] == true {
                    let e = match args["name"].as_str() {
                        Some(n) => self.doc.graphics_style(n)?,
                        None => self.doc.scene.environment.clone(),
                    };
                    v["settings_of"] = json!(args["name"].as_str().unwrap_or("the open scene"));
                    v["settings"] = e.explain();
                }
                Ok(v)
            }
            "save_style" => {
                self.doc.save_graphics_style(text("name")?, args["about"].as_str().unwrap_or(""))?;
                Ok(json!({ "saved_as": format!("styles/{}.json", text("name")?) }))
            }
            "quality" => {
                self.set_card(args)?;
                Ok(self.card_now())
            }
            "graphics_options" => {
                // What the card can do is only known once it is there.
                let words = args["find"].as_str().unwrap_or("").trim().to_lowercase();
                let mut v = graphics::explain(&self.doc.scene.environment, &self.doc.detail, &self.card_now(), &words);
                if words.is_empty() {
                    v["presets"] = json!(graphics::RECIPES.iter().map(|r| json!({ "preset": r.id, "does": r.about })).collect::<Vec<_>>());
                }
                Ok(v)
            }
            "set_graphics" => {
                let mut values = args["preset"].as_str().map(graphics::Recipe::find).transpose()?.map_or_else(Default::default, |r| r.values());
                if let Some(own) = args["options"].as_object() {
                    values.extend(own.clone());
                }
                if values.is_empty() {
                    return Err("'options' or 'preset' is needed, such as {\"options\": {\"contact_shadows\": 0.8}}".into());
                }
                // A picture from anywhere on the computer comes into the project first.
                if let Some(from) = values.get("hdri").and_then(Value::as_str).filter(|h| h.contains(['/', '\\'])) {
                    let name = crate::dome::bring(&self.doc.root, Path::new(from))?;
                    values.insert("hdri".into(), json!(name));
                }
                if let Some(name) = values.get("hdri").and_then(Value::as_str) {
                    crate::dome::check(&self.doc.root, name)?;
                }
                let wanted = graphics::sort(&values, &self.doc.detail)?;
                // The card first: it is the one that may refuse.
                if !wanted.card.is_empty() {
                    let mut all = Value::Object(wanted.card);
                    all["level"] = all["quality"].take();
                    self.set_card(&all)?;
                }
                if !wanted.look.is_empty() {
                    let op = json!({ "op": "environment", "environment": wanted.look });
                    self.doc.edit(|scene, library| doc::apply(scene, &op, library).map(drop))?;
                }
                if let Some(d) = wanted.detail {
                    self.doc.set_detail(d)?;
                }
                let (looks, project, card) = (json!(self.doc.scene.environment), json!(self.doc.detail), self.card_now());
                let now: serde_json::Map<String, Value> = values.keys().map(|k| (k.clone(), [&looks, &project, &card].iter().map(|v| graphics::tidy(&v[k])).find(|v| !v.is_null()).unwrap_or(Value::Null))).collect();
                Ok(json!({ "now": now }))
            }
            "models" => {
                let all: Vec<Value> = self.doc.model_files().iter().map(|m| self.doc.model_info(m, false)).collect();
                Ok(json!(all))
            }
            "import_model" => {
                let how = Reading { scale: args["scale"].as_f64().unwrap_or(1.0) as f32, normals_down: args["directx_normals"] == true, most_triangles: args["most_triangles"].as_u64().map(|n| (n as usize).max(1000)), most_pixels: args["most_pixels"].as_u64().unwrap_or(1024).clamp(64, 8192) as u32, ..Default::default() };
                self.doc.import_model(text("name")?, Path::new(text("path")?), how)
            }
            "make_character" => {
                let name = text("name")?;
                let old = crate::character::text(&self.doc.models(), &format!("{0}{1}", crate::character::PREFIX, name.strip_prefix(crate::character::PREFIX).unwrap_or(name))).ok();
                let made = self.doc.make_character(name, &args["settings"], args["start_from"].as_str())?;
                self.clip_of_character(name, old);
                Ok(made)
            }
            "list_clothes" => {
                let root = &self.doc.root;
                let mut v = json!({ "clothes": crate::clothes::names(root).iter().map(|n| crate::clothes::describe(root, n)).collect::<Vec<_>>() });
                if let Some(n) = args["script_of"].as_str() {
                    v["script"] = json!(crate::blender::script(root, n, None, Some(n))?);
                }
                Ok(v)
            }
            // The second half of make_clothes.
            "wear_clothes" => {
                let on: Vec<String> = match &args["on"] {
                    Value::Array(a) => a.iter().filter_map(|v| Some(v.as_str()?.to_string())).collect(),
                    Value::String(s) => vec![s.clone()],
                    _ => vec![],
                };
                let mut v = args["made"].clone();
                match self.doc.wear(text("name")?, &on) {
                    Ok(w) => v["worn_by"] = w,
                    Err(e) => v["not_put_on"] = json!(e),
                }
                self.editor.forget_clothes();
                Ok(v)
            }
            "import_animations" => self.doc.import_animations(text("model")?, Path::new(text("path")?), args["name"].as_str()),
            "import_material" => {
                self.doc.import_material(text("name")?, Path::new(text("folder")?), &args["settings"], args["directx_normals"] == true)
            }
            "materials" => Ok(json!(self.doc.all_materials().iter().map(|m| self.doc.material_info(m)).collect::<Vec<_>>())),
            "import_style" => Ok(json!(self.doc.import_style(Path::new(text("path")?))?)),
            "close" => {
                if self.doc.unsaved() && args["discard_changes"] != true {
                    return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
                }
                el.exit();
                Ok(json!({ "closing": true }))
            }
            // The next four are for the window of the tray icon, so for a person. AI tools are not told about them.
            "glance" => self.glance(el),
            "show" => self.set_hidden(false).map(|()| Value::Null),
            "hide" if self.background => self.set_hidden(true).map(|()| Value::Null),
            "quit" => {
                self.keep_unsaved();
                el.exit();
                Ok(Value::Null)
            }
            other => Err(format!("unknown command '{other}'")),
        }
    }

    /// Choose what the graphics card does, or say why it can't. Nothing changes then.
    fn set_card(&mut self, args: &Value) -> Result<(), String> {
        let turn = self.need_turn()?;
        self.need_card()?;
        drop(turn);
        let renderer = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
        let (level, upscale) = (args["level"].as_str(), args["upscale"].as_str());
        let (rays, dlss) = (args["ray_tracing"].as_bool(), args["dlss"].as_bool());
        let reflex = args["reflex"].as_str().map(Reflex::parse).transpose()?;
        if level.is_none() && upscale.is_none() && rays.is_none() && reflex.is_none() && dlss.is_none() {
            return Err("'level', 'upscale', 'dlss', 'ray_tracing' or 'reflex' is needed".into());
        }
        if dlss == Some(true) && renderer.dlss().is_none() {
            return Err(renderer.dlss_problem().into());
        }
        if reflex.is_some_and(|r| r != Reflex::Off) && renderer.reflex().is_none() {
            return Err("Reflex needs an NVIDIA graphics card, and Vulkan".into());
        }
        if rays == Some(true) && !renderer.can_trace() {
            return Err("ray tracing needs a graphics card that can do it, and Vulkan".into());
        }
        let level = level.map(|l| Quality::parse(l).ok_or("the level must be low, medium, high or ultra")).transpose()?;
        let upscale = upscale.map(|u| Upscale::parse(u).ok_or("upscale must be off, native, quality, balanced or performance")).transpose()?;
        if let Some(q) = level {
            renderer.set_quality(q);
        }
        if let Some(on) = dlss {
            renderer.set_dlss(on);
        }
        if let Some(u) = upscale {
            renderer.set_upscale(u);
        }
        if let Some(mode) = reflex {
            renderer.set_reflex(mode);
        }
        if let Some(on) = rays {
            renderer.set_rays(on);
        }
        Ok(())
    }
    fn card_now(&self) -> Value {
        let r = self.renderer.as_ref();
        let o = r.map_or(self.options, |r| r.options);
        let mut v = json!({ "reflex": r.and_then(|r| r.reflex()), "ray_tracing": o.rays, "quality": o.quality, "upscale": o.upscale, "dlss": r.and_then(|r| r.dlss()) == Some(true) });
        if let Some(r) = r {
            v["drawn_at"] = json!(r.drawn_size());
        }
        v
    }

    fn doing(&self) -> String {
        if let Some(b) = &self.bench {
            return format!("Measuring speed, {:.0} s left", (WARM_UP + b.seconds - b.age).max(0.0));
        }
        if self.queue.is_some() {
            return "Waiting for a quiet moment to measure speed".into();
        }
        if self.paused {
            return "Resting while another test measures speed".into();
        }
        match (&self.walk, &self.play) {
            (Some(w), _) if w.left >= 1.0 => format!("Walking, {:.0} s left", w.left),
            (Some(_), _) => "Walking".into(),
            (_, Some(_)) => "Playing".into(),
            _ => "Building".into(),
        }
    }

    /// What this test is doing, with a small picture when that disturbs nobody.
    fn glance(&mut self, el: &ActiveEventLoop) -> Result<Value, String> {
        let mut png = None;
        if self.bench.is_none() && self.queue.is_none() {
            // Not worth waking the graphics card for while the person needs it.
            let turn = if self.hidden && (!self.in_use || self.renderer.is_some()) { runs::try_to_draw(self.in_use) } else { None };
            if turn.is_some() || !self.hidden {
                self.need_card()?;
                if self.hidden {
                    self.sync();
                    if let Some(r) = &mut self.renderer {
                        r.no_hurry();
                    }
                    self.frame(true, el)?;
                }
                if let Some(r) = &mut self.renderer {
                    let mut image = r.screenshot(false)?;
                    while image.width > GLANCE_WIDTH {
                        image = image.half();
                    }
                    png = Some(base64::prelude::BASE64_STANDARD.encode(image.png()?));
                }
            }
        }
        let recent: Vec<Value> = self.recent.iter().map(|(t, w)| json!([t.elapsed().as_secs(), w])).collect();
        Ok(json!({
            "doing": self.doing(), "scene": self.doc.scene.name, "unsaved": self.doc.unsaved(), "recent": recent,
            "errors": self.play.as_ref().map_or(0, |p| p.game().log.errors), "png": png,
        }))
    }
}

/// The interface for a window, with nothing of it on the graphics card yet.
fn interface_for(window: &Arc<Window>, proxy: &EventLoopProxy<Wake>) -> (egui::Context, egui_winit::State) {
    let ctx = egui::Context::default();
    front::forget();
    front::dress(&ctx);
    crate::menu::paint::dress(&ctx);
    let proxy = proxy.clone();
    ctx.set_request_repaint_callback(move |r| drop(proxy.send_event(Wake::Paint(r.delay))));
    let state = egui_winit::State::new(ctx.clone(), ctx.viewport_id(), window, None, None, Some(8192));
    (ctx, state)
}

/// What an AI tool asks for, in words for the person. Nothing for questions that change nothing.
fn in_words(command: &str, args: &Value) -> Option<String> {
    let of = |k: &str| args[k].as_str().unwrap_or("").to_string();
    Some(match command {
        "apply" => match args["ops"].as_array().map_or(0, Vec::len) {
            1 => "Changed the scene".into(),
            n => format!("Made {n} changes to the scene"),
        },
        "walk" => format!("Walked for {} s", args["seconds"].as_f64().unwrap_or(1.0)),
        "screenshot" => "Took a picture".into(),
        "benchmark" => "Measured speed".into(),
        "play" => "Started playing".into(),
        "stop" => "Stopped playing".into(),
        "save" => "Saved the scene".into(),
        "open" => format!("Opened {}", of("name")),
        "undo" => "Took back a change".into(),
        "redo" => "Brought back a change".into(),
        "start_game" => format!("Started from the game {}", of("game")),
        "write_roblox_script" => format!("Wrote the Roblox script {}", of("name")),
        "use_roblox_scripts" => "Chose the scripts of the Roblox game".into(),
        "press_roblox" if args["what"].is_string() => format!("Pressed {}", of("what")),
        "export_roblox" => "Made a Roblox place".into(),
        "import_roblox" => "Brought in a Roblox place".into(),
        "publish_roblox" => "Sent the game to Roblox".into(),
        "write_script" => format!("Wrote the script {}", of("name")),
        "run_code" => "Ran a line of code".into(),
        "enemies" => "Looked at the enemies".into(),
        "find_way" => "Looked for a way".into(),
        "write_sound" | "change_sound" => format!("Worked on the sound {}", of("name")),
        "write_effect" | "change_effect" => format!("Worked on the effect {}", of("name")),
        "delete_effect" => format!("Deleted the effect {}", of("name")),
        "preview_effect" => "Looked at an effect".into(),
        "write_skin" | "change_skin" => format!("Worked on the {} {}", args["kind"].as_str().unwrap_or("skin"), of("name")),
        "delete_skin" => format!("Deleted the {} {}", args["kind"].as_str().unwrap_or("skin"), of("name")),
        "preview_skin" => format!("Looked at the {} {}", args["kind"].as_str().unwrap_or("skin"), of("name")),
        "search_assets" => format!("Looked for the asset {}", of("words")),
        "look_at_asset" => "Looked at an asset".into(),
        "add_asset" => "Brought an asset into the project".into(),
        "write_menu" | "change_menu" => format!("Worked on the menu {}", of("name")),
        "write_badge" | "change_badge" => format!("Worked on the badge {}", of("name")),
        "preview_badge" => format!("Looked at the badge {}", of("name")),
        "press_menu" => "Pressed through a menu".into(),
        "make_character" => format!("Made the character {}", of("name")),
        "make_clothes" | "wear_clothes" => format!("Made {} to wear", of("name")),
        "make_clip" => "Filmed a clip".into(),
        "look_at_cutscene" => format!("Looked at the cutscene {}", of("name")),
        "camera" => "Moved the view".into(),
        "quality" => "Changed the quality".into(),
        "set_graphics" => "Changed graphics options".into(),
        "game_settings" if args.as_object().is_some_and(|a| !a.is_empty()) => "Changed the settings of the game".into(),
        "export_game" => "Exported the game".into(),
        "open_game" => "Opened the game for you".into(),
        "controls" if args.as_object().is_some_and(|a| !a.is_empty()) => "Changed the controls".into(),
        "save_game" => format!("Saved the game as {}", of("slot")),
        "load_game" => format!("Loaded the saved game {}", of("slot")),
        "import_model" | "import_material" => format!("Imported {}", of("name")),
        "write_motion" | "change_motion" => format!("Changed the motion {}", of("name")),
        "preview_motion" => format!("Looked at the motion {}", of("name")),
        "give_motion" => format!("Gave {} a motion", of("model")),
        "import_motion" => "Imported a motion".into(),
        "import_animations" => format!("Imported animations for {}", of("model")),
        _ => return None,
    })
}

fn round(v: Vec3) -> [f32; 3] {
    v.to_array().map(|x| (x * 1000.0).round() / 1000.0)
}

/// A screenshot for AI tools.
fn answer_picture(root: &Path, mut image: render::Image, args: &Value) -> Result<Value, String> {
    if args["full_size"] != true {
        while image.width > 1600 {
            image = image.half();
        }
    }
    let png = image.png()?;
    if let Some(name) = args["save_as"].as_str() {
        let folder = root.join("reports");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        std::fs::write(folder.join(format!("{}.png", crate::assets::plain_name(name)?)), &png).map_err(|e| e.to_string())?;
    }
    Ok(json!({ "width": image.width, "height": image.height, "png": base64::prelude::BASE64_STANDARD.encode(png) }))
}
fn merge(into: &mut Value, from: Value) {
    if let (Value::Object(a), Value::Object(b)) = (into, from) {
        a.extend(b);
    }
}

/// The date and time as 2026-12-27T18:03:09Z.
fn utc_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let z = s / 86400 + 719468;
    let (era, doe) = (z / 146097, z % 146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as u64;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// Sticks and triggers as they are now, and buttons that were down before the game began.
fn hold(input: &mut crate::controls::Buttons, held: &Held) {
    held.buttons.iter().for_each(|b| if !input.holds(b) { input.press(b, true) });
    (0..2).for_each(|i| (input.stick(i, held.sticks[i]), input.trigger(i, held.triggers[i])).0);
    input.maker = held.maker;
}

/// The name of a key in scripts.
fn key_name(key: KeyCode) -> String {
    let name = format!("{key:?}").to_lowercase();
    let short = ["key", "digit", "arrow"].iter().find_map(|p| name.strip_prefix(p)).filter(|n| !n.is_empty()).unwrap_or(&name);
    match short {
        "shiftleft" | "shiftright" => "shift",
        "controlleft" | "controlright" => "ctrl",
        "altleft" | "altright" => "alt",
        other => other,
    }
    .into()
}

/// The buttons over a running game, while the mouse is free.
fn bar(ui: &mut egui::Ui, asks: &mut frame::Asks) -> Vec<Action> {
    use railshot_front::look::{Kind, icon};
    let (c, screen) = (front::DARK, ui.ctx().content_rect());
    let mut actions = vec![];
    let strip = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), 72.0));
    let drag = ui.interact(strip, ui.scope_id().with("strip"), egui::Sense::click_and_drag());
    asks.drag |= drag.drag_started();
    let r = egui::Rect::from_center_size(pos2(screen.center().x, 40.0), egui::vec2(452.0, 56.0));
    let p = ui.painter().clone();
    front::shadow(&p, &c, r, 28.0, 10, 30, 0.2);
    p.rect_filled(r, front::round(28.0), c.panel);
    let (a, q) = front::pill(ui, &c, r.min + egui::vec2(8.0, 8.0), false, 40.0, Kind::Main, Some(icon::LEFT), "Back to the editor");
    if a.on_hover_text("F1").clicked() {
        actions.push(Action::Edit);
    }
    let (a, q) = front::pill(ui, &c, pos2(q.right() + 8.0, q.top()), false, 40.0, Kind::Plain, Some(icon::AGAIN), "Restart");
    if a.clicked() {
        actions.push(Action::Again);
    }
    let mut x = q.right() + 30.0;
    for (name, path) in [("Full screen", icon::MAXIMISE), ("Minimise", icon::MINIMISE), ("Close", icon::CLOSE)] {
        if front::round_button(ui, &c, name, pos2(x, r.center().y), 34.0, path, None).on_hover_text(name).clicked() {
            match name {
                "Close" => asks.close = true,
                "Minimise" => asks.minimise = true,
                _ => actions.push(Action::Full),
            }
        }
        x += 38.0;
    }
    actions
}

fn hud(ui: &mut egui::Ui, s: Option<&Stats>, hint: bool, captured: bool, game: &Game) {
    let paint = ui.ctx().layer_painter(egui::LayerId::background());
    let screen = ui.ctx().content_rect();
    let shade = Color32::from_black_alpha(170);
    let text = |at: egui::Pos2, align: Align2, text: String, size: f32, color: Color32| {
        let font = FontId::proportional(size);
        paint.text(at + egui::vec2(1.0, 1.0), align, &text, font.clone(), shade);
        paint.text(at, align, text, font, color)
    };
    if let Some(s) = s {
        let low = format!("1% low {:.0}   ·   {:.2} ms", s.fps_1_percent_low, s.frame_ms_median);
        if game.world.menus.is_empty() {
            let big = text(pos2(20.0, 14.0), Align2::LEFT_TOP, format!("{:.0}", s.fps_average), 30.0, front::DARK.ink);
            text(big.right_bottom() + egui::vec2(6.0, -5.0), Align2::LEFT_BOTTOM, "FPS".into(), 13.0, front::DARK.muted);
            text(pos2(20.0, big.max.y), Align2::LEFT_TOP, low, 13.0, front::DARK.muted);
        } else {
            // Out of the way of the game's own displays.
            text(pos2(10.0, 6.0), Align2::LEFT_TOP, format!("{:.0} FPS   ·   {low}", s.fps_average), 12.0, front::DARK.muted);
        }
    }
    for t in game.world.texts.values() {
        let at = screen.min + screen.size() * egui::vec2(t.x, t.y);
        let [r, g, b] = t.color;
        text(at, Align2::CENTER_CENTER, t.text.clone(), t.size, Color32::from_rgb(r, g, b));
    }
    let c = screen.center();
    let kind = game.player.settings.kind;
    if let Some(r) = &game.world.roblox {
        crate::roblox::screen::paint(&paint, screen, &r.paint);
    }
    let roblox = game.world.roblox.as_ref().is_some_and(|r| !r.holds_mouse && kind != PlayerKind::FirstPerson);
    if kind.mouse_look() && !roblox && game.camera.is_none() && game.cutscene.is_none() {
        paint.circle_filled(c, 2.6, shade);
        paint.circle_filled(c, 1.6, front::DARK.ink);
    }
    if hint {
        let keys = if kind == PlayerKind::None {
            "F1 editor   ·   F11 full screen"
        } else if roblox {
            "WASD walk   ·   Space jump   ·   Right mouse button turns the view   ·   Wheel zooms   ·   F1 editor"
        } else if captured || !kind.mouse_look() {
            "WASD walk   ·   Shift run   ·   Space jump   ·   F1 editor   ·   Esc menu"
        } else {
            "Click to look around   ·   F1 editor   ·   F11 full screen"
        };
        text(pos2(c.x, screen.max.y - 24.0), Align2::CENTER_BOTTOM, keys.into(), 14.0, front::DARK.ink);
    }
}


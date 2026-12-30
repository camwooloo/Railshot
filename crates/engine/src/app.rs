//! Ties everything together: the window, input, playing, editing and requests from AI tools.

use crate::Args;
use crate::assets::Reading;
use crate::audio::Audio;
use crate::world::{How, PLAYER, Sound};
use crate::doc::{self, Doc};
use crate::editor::{self, Action, Editor, Facts};
use crate::perf::{Perf, Stats};
use crate::play::{Game, Play};
use crate::player::Input;
use crate::remote::{Link, Reply, Request};
use crate::discord::{self, Discord};
use crate::reflex::Reflex;
use crate::render::{Quality, Upscale, Renderer, View};
use crate::scene::PlayerKind;
use crate::script;
use crate::tray::{self, Tray, TrayEvent};
use base64::Engine as _;
use egui::{Align2, Color32, FontId, pos2};
use glam::{Quat, Vec2, Vec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

/// The editor doesn't need thousands of frames. This leaves the graphics card cool.
const EDITOR_FPS: f32 = 240.0;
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

/// What can wake the engine besides the window itself.
#[derive(Debug)]
pub enum Wake {
    Request(Request),
    Tray(TrayEvent),
}

pub fn run(args: Args) -> Result<(), String> {
    let mut doc = Doc::open(&args.root, args.scene.as_deref())?;
    if let Some(game) = &args.game {
        doc.start_game(game, args.style.as_deref(), None, None)?;
    }
    let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
    let link = match args.bench {
        Some(_) => None,
        None => Some(crate::remote::listen(&args.root, events.create_proxy())?),
    };
    let proxy = events.create_proxy();
    let mut app = App { proxy, args, doc: Some(doc), link, engine: None, error: None };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

struct App {
    proxy: EventLoopProxy<Wake>,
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
        match Engine::new(el, &self.args, doc, &self.proxy) {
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
            (None, Wake::Request(r)) => drop(r.reply.send(Err("the engine is still starting".into()))),
            (Some(e), Wake::Tray(t)) => e.tray_event(el, t),
            (None, Wake::Tray(_)) => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(e) = &mut self.engine else { return };
        if let Some(until) = e.wait_until() {
            el.set_control_flow(ControlFlow::WaitUntil(until));
            return;
        }
        el.set_control_flow(ControlFlow::Poll);
        if let Err(problem) = e.frame(false) {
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
}

/// A walk that an AI tool has asked for.
struct Walk {
    input: Input,
    left: f32,
    /// Keys to hold down meanwhile, by the names scripts use.
    keys: Vec<String>,
    reply: Reply,
}

struct Engine {
    /// Only there when started in the background. Closing the window then goes back to the tray.
    tray: Option<Tray>,
    hidden: bool,
    mute: bool,
    window: Arc<Window>,
    renderer: Renderer,
    ctx: egui::Context,
    egui: egui_winit::State,
    doc: Doc,
    editor: Editor,
    play: Option<Play>,
    audio: Option<Audio>,
    perf: Perf,
    stats: Stats,
    keys: HashSet<KeyCode>,
    jump: bool,
    /// Where the mouse pointer is in the window, from 0 to 1.
    pointer: Vec2,
    last_follow: Instant,
    last_script_check: Instant,
    last_listen: Instant,
    captured: bool,
    focused: bool,
    seen: (u64, u64),
    started: Instant,
    last_frame: Instant,
    last_hud: Option<Instant>,
    playing_since: Instant,
    note: Option<(String, Instant)>,
    bench: Option<Bench>,
    walk: Option<Walk>,
    /// Only there while a person plays in the window, and the project has an application id.
    discord: Option<Discord>,
    quit: bool,
}

impl Engine {
    fn new(el: &ActiveEventLoop, args: &Args, doc: Doc, proxy: &EventLoopProxy<Wake>) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("Railshot")
            .with_inner_size(PhysicalSize::new(args.size.0, args.size.1))
            .with_visible(!args.background)
            .with_active(!args.no_focus && !args.background)
            .with_fullscreen((args.fullscreen && !args.background).then_some(Fullscreen::Borderless(None)));
        let window = Arc::new(el.create_window(attributes).map_err(|e| e.to_string())?);
        tray::dress(&window);
        let mut renderer = Renderer::new(window.clone(), args.render)?;
        renderer.set_offscreen(args.background);
        // Without the icon the engine still works, and AI tools can still close it.
        let tray = args.background.then(|| Tray::new(proxy.clone(), window.scale_factor())).and_then(|t| t.map_err(|e| eprintln!("no tray icon: {e}")).ok());
        let ctx = egui::Context::default();
        editor::dress(&ctx);
        let egui = egui_winit::State::new(ctx.clone(), ctx.viewport_id(), &window, None, None, Some(8192));
        let now = Instant::now();
        let mut engine = Self {
            tray,
            hidden: args.background,
            mute: args.mute,
            window,
            renderer,
            ctx,
            egui,
            doc,
            editor: Editor::new(),
            play: None,
            audio: if args.mute || args.background { None } else { Audio::new() },
            perf: Perf::new(2.0),
            stats: Stats::default(),
            keys: HashSet::new(),
            jump: false,
            pointer: Vec2::splat(0.5),
            last_follow: now,
            last_script_check: now,
            last_listen: now,
            captured: false,
            focused: !args.no_focus && !args.background,
            seen: (0, 0),
            started: now,
            last_frame: now,
            last_hud: None,
            playing_since: now,
            note: None,
            bench: None,
            walk: None,
            discord: None,
            quit: false,
        };
        if let Some(seconds) = args.bench {
            engine.start_bench(seconds, None);
        } else if !args.edit {
            engine.start_play();
        }
        Ok(engine)
    }

    fn tray_event(&mut self, el: &ActiveEventLoop, event: TrayEvent) {
        match event {
            TrayEvent::Open => self.set_hidden(false),
            TrayEvent::Hide => self.set_hidden(true),
            TrayEvent::Quit => {
                self.keep_unsaved();
                el.exit();
            }
        }
    }

    /// Only a person opens or hides the window. AI tools have no command for it.
    fn set_hidden(&mut self, hidden: bool) {
        if !hidden {
            self.window.set_minimized(false);
            self.window.set_visible(true);
            self.window.focus_window();
        }
        if hidden == self.hidden || self.bench.is_some() && hidden {
            return;
        }
        self.hidden = hidden;
        self.editor.studio.silence();
        if hidden {
            self.capture(false);
            self.keys.clear();
            self.editor.flying = false;
            self.focused = false;
            self.window.set_fullscreen(None);
            self.window.set_visible(false);
            self.audio = None;
        } else if !self.mute {
            self.audio = Audio::new();
            if self.play.is_some() {
                self.start_sound();
            }
        }
        self.renderer.set_offscreen(hidden);
        self.after_switch();
    }

    fn start_play(&mut self) {
        self.doc.commit();
        self.editor.studio.silence();
        self.need_person();
        // The next scene of a running game goes on with the same group of players.
        let before = self.play.take().map(|p| std::mem::take(&mut p.game_mut().world.discord)).unwrap_or_default();
        self.play = Some(Play::after(before, &self.doc.scene, self.doc.library.clone(), &self.doc.scripts()));
        self.start_sound();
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
        a.begin(&self.doc.sounds(), &crate::studio::needed(&w.scene, &self.doc.scripts(), &w.own_sounds));
        let music = crate::world::music(&w.scene);
        // What a script has already chosen as it started comes after this.
        w.sounds.insert(0, music);
        if let Some((name, volume)) = crate::world::ambience(&w.scene) {
            w.sounds.push(Sound { name, volume, pitch: 1.0, at: None, how: How::Loop });
        }
    }
    fn stop_play(&mut self) {
        self.play = None;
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

    /// Whether playing takes the mouse. Games with a pointer leave it free.
    fn takes_mouse(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.game().player.settings.kind.mouse_look())
    }

    /// Tell scripts about a key or mouse button.
    fn tell(&self, name: String, down: bool) {
        let Some(p) = &self.play else { return };
        let input = &mut p.game_mut().world.input;
        if down {
            if input.down.insert(name.clone()) {
                input.pressed.insert(name);
            }
        } else {
            input.down.remove(&name);
        }
    }

    fn mouse(&mut self, x: f32, y: f32) {
        if !self.captured {
            return;
        }
        match &mut self.play {
            Some(p) => p.look(x * LOOK, y * LOOK),
            None => self.editor.look(x * LOOK * 1.6, y * LOOK * 1.6),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        let to_ui = !(self.captured && matches!(event, WindowEvent::CursorMoved { .. }));
        if to_ui {
            let _ = self.egui.on_window_event(&self.window, &event);
        }
        match event {
            WindowEvent::CloseRequested if self.tray.is_some() => self.set_hidden(true),
            WindowEvent::CloseRequested => {
                self.keep_unsaved();
                el.exit();
            }
            WindowEvent::Resized(s) => {
                self.renderer.resize(s.width, s.height);
                self.last_hud = None;
            }
            WindowEvent::Focused(on) => {
                self.focused = on;
                if !on {
                    self.keys.clear();
                    if let Some(p) = &self.play {
                        p.game_mut().world.input.down.clear();
                    }
                    self.editor.flying = false;
                    self.capture(false);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (w, h) = self.renderer.size();
                self.pointer = Vec2::new(position.x as f32 / w as f32, position.y as f32 / h as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let number = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => 2,
                    _ => 3,
                };
                let down = state == ElementState::Pressed;
                if self.takes_mouse() && self.bench.is_none() && down && !self.captured {
                    self.capture(true); // This click only takes the mouse.
                } else {
                    self.tell(format!("mouse{number}"), down);
                }
                if self.play.is_none() && button == MouseButton::Right && state == ElementState::Released {
                    self.editor.flying = false;
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return };
                if !event.repeat {
                    self.tell(key_name(key), event.state == ElementState::Pressed);
                }
                if event.state == ElementState::Released {
                    self.keys.remove(&key);
                    return;
                }
                self.keys.insert(key);
                if event.repeat {
                    return;
                }
                match key {
                    KeyCode::F1 if self.bench.is_none() => {
                        if self.play.is_some() {
                            self.stop_play();
                        } else {
                            self.start_play();
                            self.capture(self.takes_mouse());
                        }
                    }
                    KeyCode::F11 => {
                        let full = self.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                        self.window.set_fullscreen(full);
                    }
                    KeyCode::Escape if self.play.is_some() => self.capture(false),
                    KeyCode::Space => self.jump = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Changes that were never saved go into a file of their own when the window closes.
    fn keep_unsaved(&mut self) {
        self.doc.commit();
        if self.doc.unsaved() {
            let name: String = format!("{}-unsaved", self.doc.file).chars().rev().take(64).collect::<Vec<_>>().into_iter().rev().collect();
            match self.doc.save(Some(&name)) {
                Ok(f) => println!("Your unsaved changes are in {f}"),
                Err(e) => eprintln!("{e}"),
            }
        }
    }

    /// The limit on frames right now, if there is one.
    fn cap(&self) -> Option<f32> {
        if self.hidden && self.bench.is_none() {
            return Some(if self.play.is_some() { HIDDEN_PLAY_FPS } else { HIDDEN_EDIT_FPS });
        }
        match (self.bench.is_some(), self.focused, self.play.is_some()) {
            (true, ..) | (_, true, true) => None,
            (_, true, false) => Some(EDITOR_FPS),
            (_, false, _) => Some(BACKGROUND_FPS),
        }
    }
    fn wait_until(&self) -> Option<Instant> {
        let due = self.last_frame + Duration::from_secs_f32(1.0 / self.cap()?);
        (Instant::now() < due).then_some(due)
    }

    fn key(&self, k: KeyCode) -> f32 {
        self.keys.contains(&k) as u32 as f32
    }
    fn shift(&self) -> bool {
        self.keys.contains(&KeyCode::ShiftLeft)
    }

    /// `picture` asks for a drawn frame even when there is no window.
    fn frame(&mut self, picture: bool) -> Result<(), String> {
        self.renderer.input_read();
        let now = Instant::now();
        let real = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        let dt = real.min(0.1);

        let mut input = Input {
            walk: Vec2::new(
                self.key(KeyCode::KeyD) - self.key(KeyCode::KeyA),
                self.key(KeyCode::KeyW) - self.key(KeyCode::KeyS),
            ),
            run: self.shift(),
            jump: std::mem::take(&mut self.jump),
            let_go: !self.keys.contains(&KeyCode::Space),
        };
        if let Some(w) = &mut self.walk {
            input = w.input;
            if let Some(p) = &self.play
                && !w.keys.is_empty()
            {
                let keys = &mut p.game_mut().world.input;
                for k in &w.keys {
                    if keys.down.insert(k.clone()) {
                        keys.pressed.insert(k.clone());
                    }
                }
            }
            w.input.jump = false;
            w.left -= dt;
        }
        if self.play.is_some() {
            self.advance(now, dt, if self.bench.is_some() { Input::default() } else { input })?;
        } else {
            self.capture(self.editor.flying);
            if self.editor.flying {
                let up = self.key(KeyCode::KeyE) - self.key(KeyCode::KeyQ);
                let fast = self.shift();
                self.editor.fly(dt, Vec3::new(input.walk.x, up, -input.walk.y), fast);
            }
        }
        if self.walk.as_ref().is_some_and(|w| w.left <= 0.0)
            && let Some(w) = self.walk.take()
        {
            if let Some(p) = &self.play {
                for k in &w.keys {
                    p.game_mut().world.input.down.remove(k);
                }
            }
            let mut result = self.player();
            merge(&mut result, self.log(20));
            let _ = w.reply.send(Ok(result));
        }

        self.tell_discord();
        self.sync();
        if self.hidden && self.bench.is_none() && !picture {
            return Ok(());
        }
        self.interface(now);
        let view = self.view();
        let exposure = self.doc.scene.environment.exposure;
        let drawn = self.renderer.render(&view, (now - self.started).as_secs_f32(), exposure)?;
        if !drawn {
            // Minimised or covered. Don't spin.
            std::thread::sleep(Duration::from_millis(5));
        }
        let cpu = (now.elapsed().as_secs_f32() - self.renderer.waited).max(0.0);
        self.perf.add(real, cpu);
        self.bench_frame(real, cpu, drawn);
        Ok(())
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

    /// One frame of the running game.
    fn advance(&mut self, now: Instant, dt: f32, input: Input) -> Result<(), String> {
        let Some(p) = &mut self.play else { return Ok(()) };
        if p.scripts().is_some() {
            let at = Vec2::new(self.pointer.x * 2.0 - 1.0, 1.0 - self.pointer.y * 2.0);
            let view = p.view();
            let tall = (view.fov * 0.5).tan();
            let dir = view.rot * Vec3::new(at.x * tall * self.renderer.aspect(), at.y * tall, -1.0).normalize();
            p.game_mut().world.input.pointer = (view.eye, dir);
        }
        p.update(dt, input);
        let (sounds, next, words) = {
            let w = &mut p.game_mut().world;
            (std::mem::take(&mut w.sounds), w.next_scene.take(), std::mem::take(&mut w.texts_changed))
        };
        if let Some(a) = &mut self.audio {
            let view = p.view();
            {
                let g = p.game();
                let ear = if g.player.exists() && g.camera.is_none() { g.player.feet() + Vec3::Y * g.player.settings.height * 0.9 } else { view.eye };
                a.volume = g.world.scene.sound.volume;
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
        if let Some(name) = next {
            let done = if self.doc.unsaved() { Err("the open scene has unsaved changes".into()) } else { self.doc.load(&name).map(drop) };
            match done {
                Ok(()) => self.start_play(),
                Err(e) => {
                    let g = &mut *p.game_mut();
                    g.log.errors += 1;
                    g.log.add(g.world.time, format!("error: load_scene(\"{name}\"): {e}"));
                }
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

    /// The last lines that scripts have written, while playing.
    fn log(&self, count: usize) -> Value {
        let Some(p) = &self.play else { return json!({}) };
        let g = p.game();
        if g.log.lines.is_empty() && p.scripts().is_none() && g.world.heard.is_empty() {
            return json!({});
        }
        let skip = g.log.lines.len().saturating_sub(count);
        let lines: Vec<String> = g.log.lines.iter().skip(skip).map(|(t, l)| format!("{t:.2}s {l}")).collect();
        let texts: serde_json::Map<String, Value> = g.world.texts.iter().map(|(k, t)| (k.clone(), json!(t.text))).collect();
        json!({ "log": lines, "script_errors": g.log.errors, "texts_on_screen": texts,
            "last_sounds": g.world.heard.iter().map(|(t, n)| format!("{t:.2}s {n}")).collect::<Vec<_>>() })
    }

    fn view(&self) -> View {
        if let Some(b) = &self.bench {
            return self.route(b.age);
        }
        match &self.play {
            Some(p) => p.view(),
            None => self.editor.view(),
        }
    }

    /// Bring the graphics card up to date with the scene.
    fn sync(&mut self) {
        if self.play.is_some() && self.seen.1 != self.doc.revision {
            self.need_person();
        }
        if self.seen.0 != self.doc.assets_revision || self.renderer.pictures_wanted {
            self.seen = (self.doc.assets_revision, 0);
            let models: Vec<_> = self.doc.library.models.iter().map(|m| &m.1).collect();
            let surfaces: Vec<_> = self.doc.library.surfaces.iter().map(|m| &m.1).collect();
            self.renderer.set_models(&models, &surfaces);
            self.renderer.set_style(&self.doc.style);
        }
        let changed = self.seen.1 != self.doc.revision;
        if changed {
            if self.seen.1 != 0
                && let Some(p) = &mut self.play
            {
                p.rebuild(&self.doc.scene, self.doc.library.clone(), &self.doc.scripts());
            }
            self.seen.1 = self.doc.revision;
            self.renderer.set_environment(&self.doc.scene.environment, self.doc.room(), self.doc.scene.spawn.into());
            let star = if self.doc.unsaved() { "*" } else { "" };
            self.window.set_title(&format!("{}{star}", self.doc.scene.name));
        }
        match &mut self.play {
            Some(p) => {
                let now = Instant::now();
                if changed || now - self.last_follow >= FOLLOW_EVERY && p.take_moved() {
                    self.last_follow = now;
                    let (doc, renderer) = (&self.doc, &mut self.renderer);
                    p.draw(|scene, poses, figures, more| {
                        let mut shown = vec![];
                        let mut items = doc.items(&scene.objects, poses, figures, &mut shown);
                        items.extend(doc.items(more, &Default::default(), figures, &mut shown));
                        renderer.set_items(&items, &shown, !changed);
                        renderer.set_lights(&doc.lights(&scene.objects, poses));
                    });
                }
            }
            None if changed => {
                let (objects, still) = (&self.doc.scene.objects, Default::default());
                let mut shown = vec![];
                let items = self.doc.items(objects, &still, &Default::default(), &mut shown);
                self.renderer.set_items(&items, &shown, false);
                self.renderer.set_lights(&self.doc.lights(objects, &still));
            }
            None => {}
        }
    }

    fn interface(&mut self, now: Instant) {
        // While playing, the counter is redrawn a few times a second. The picture of it is kept in between.
        if self.play.is_some() && self.last_hud.is_some_and(|t| now - t < HUD_EVERY) {
            return;
        }
        if self.last_hud.is_none_or(|t| now - t >= HUD_EVERY) {
            self.stats = self.perf.stats();
            self.last_hud = Some(now);
        }
        if self.note.as_ref().is_some_and(|n| now - n.1 > Duration::from_secs(5)) {
            self.note = None;
        }
        let raw = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx.clone();
        let mut actions = vec![];
        let out = if let Some(p) = &self.play {
            let game = p.game();
            let hint = !self.captured || self.playing_since.elapsed() < Duration::from_secs(8);
            let (stats, bench, captured) = (self.stats, self.bench.is_some(), self.captured);
            ctx.run_ui(raw, |ui| hud(ui, &stats, hint && !bench, captured, &game))
        } else {
            let facts = Facts {
                perf: &self.perf,
                stats: self.stats,
                gpu: self.renderer.gpu_times,
                triangles: self.renderer.triangles,
                draw_calls: self.renderer.draw_calls,
                adapter: &self.renderer.adapter_name,
                note: self.note.as_ref().map(|n| n.0.as_str()),
                quality: self.renderer.options.quality,
                upscale: self.renderer.options.upscale,
                dlss: self.renderer.dlss(),
                reflex: self.renderer.reflex(),
                rays: self.renderer.can_trace().then_some(self.renderer.options.rays),
            };
            let (editor, doc) = (&mut self.editor, &mut self.doc);
            // The closure may run twice, so what it asks for is only kept from the last time.
            ctx.run_ui(raw, |ui| actions = editor.show(ui, doc, &facts))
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
        self.renderer.set_ui(out.textures_delta, jobs, out.pixels_per_point);
        for a in actions {
            match a {
                Action::Play => {
                    self.start_play();
                    self.capture(self.takes_mouse());
                }
                Action::StartGame(game) => match self.doc.start_game(game, None, None, None) {
                    Ok(starter) => {
                        self.look_from(starter);
                        self.note = Some((format!("{}. Save it to keep it", starter.about), now));
                    }
                    Err(e) => self.note = Some((e, now)),
                },
                Action::Quality(q) => self.renderer.set_quality(q),
                Action::Upscale(u) => self.renderer.set_upscale(u),
                Action::Dlss(on) => self.renderer.set_dlss(on),
                Action::Reflex(mode) => self.renderer.set_reflex(mode),
                Action::Rays(on) => self.renderer.set_rays(on),
                Action::Note(n) => self.note = Some((n, now)),
                Action::Choose { folder } => {
                    let ask = rfd::FileDialog::new().set_parent(&*self.window);
                    let chosen = if folder {
                        ask.set_title("A folder with a model or with pictures").pick_folder()
                    } else {
                        ask.set_title("Import a model").add_filter("Models", &["glb", "gltf", "fbx", "obj", "stl", "json"]).pick_file()
                    };
                    if let Some(path) = chosen {
                        self.note = Some((self.editor.bring_in(&mut self.doc, &path), now));
                    }
                }
                Action::BringIn(paths) => {
                    let said: Vec<String> = paths.iter().map(|p| self.editor.bring_in(&mut self.doc, p)).collect();
                    self.note = Some((said.join(". "), now));
                }
            }
        }
        if self.play.is_none() {
            self.sync();
        }
    }

    // Benchmark

    fn start_bench(&mut self, seconds: f32, reply: Option<Reply>) {
        self.renderer.hurry();
        let was_playing = self.play.is_some();
        self.start_play();
        self.capture(false);
        self.bench = Some(Bench { seconds, age: 0.0, perf: Perf::new(1000.0), was_playing, reply });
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
            "msaa": self.renderer.options.msaa,
            "latency": self.renderer.options.latency,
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
        let g = self.renderer.gpu_times;
        let (w, h) = self.renderer.size();
        json!({
            "graphics_card": self.renderer.adapter_name,
            "backend": self.renderer.backend,
            "present_mode": self.renderer.present_mode(),
            "width": w,
            "height": h,
            "quality": self.renderer.options.quality,
            "upscale": self.renderer.options.upscale,
            "dlss": match self.renderer.dlss() {
                None => self.renderer.dlss_problem(),
                Some(true) if self.renderer.dlss_starting() => "starting",
                Some(true) if self.renderer.options.upscale != Upscale::Off => "on",
                Some(true) => "on, once upscaling is on",
                Some(false) => "off",
            },
            "reflex": self.renderer.reflex().map_or(json!("not possible here"), |r| json!(r)),
            "input_delay": self.renderer.delay(),
            "ray_tracing": if !self.renderer.can_trace() { "not possible here" } else if self.renderer.options.rays { "on" } else { "off" },
            "drawn_at": self.renderer.drawn_size(),
            "gpu_ms": { "effects": g.effects, "scene": g.scene, "upscale": g.upscale, "bloom": g.bloom, "finish": g.finish, "figures": g.figures, "shadows": g.shadows, "total": g.total() },
            "draw_calls": self.renderer.draw_calls,
            "triangles": self.renderer.triangles,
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
        if crate::studio::tools::knows(&r.command) {
            return crate::studio::tools::request(&mut self.doc, &mut self.editor.studio, r);
        }
        // These two answer later.
        match r.command.as_str() {
            "benchmark" => {
                if self.bench.is_some() {
                    return drop(r.reply.send(Err("a benchmark is already running".into())));
                }
                let seconds = r.args["seconds"].as_f64().unwrap_or(8.0).clamp(1.0, 60.0) as f32;
                return self.start_bench(seconds, Some(r.reply));
            }
            "walk" => {
                if self.walk.is_some() || self.bench.is_some() {
                    return drop(r.reply.send(Err("the engine is busy with a walk or a benchmark".into())));
                }
                if self.play.is_none() {
                    self.start_play();
                }
                let n = |k: &str| r.args[k].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
                if let Some(p) = &self.play {
                    let p = &mut p.game_mut().player;
                    p.turn(n("yaw").map_or(p.yaw, f32::to_radians), n("pitch").map_or(p.pitch, f32::to_radians));
                }
                let keys = r.args["keys"].as_array().map(|k| k.iter().filter_map(|k| Some(k.as_str()?.to_lowercase())).collect()).unwrap_or_default();
                let input = Input {
                    walk: Vec2::new(n("right").unwrap_or(0.0), n("forward").unwrap_or(0.0)).clamp_length_max(1.0),
                    run: r.args["run"] == true,
                    jump: r.args["jump"] == true,
                    let_go: false,
                };
                let left = n("seconds").unwrap_or(1.0).clamp(0.0, 30.0);
                self.walk = Some(Walk { input, left, keys, reply: r.reply });
                return;
            }
            _ => {}
        }
        let result = self.answer(el, &r.command, &r.args);
        let _ = r.reply.send(result);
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
                    "player": s.player, "sound": s.sound, "scripts": s.scripts, "environment": s.environment, "objects": objects,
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
            "save" => Ok(json!({ "saved": self.doc.save(args["name"].as_str())? })),
            "open" => {
                if self.doc.unsaved() && args["discard_changes"] != true {
                    return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
                }
                let warnings = self.doc.load(text("name")?)?;
                if self.play.is_some() {
                    self.start_play();
                }
                Ok(json!({ "opened": self.doc.file, "objects": self.doc.scene.objects.len(), "warnings": warnings }))
            }
            "undo" => Ok(json!({ "undone": self.doc.undo() })),
            "redo" => Ok(json!({ "redone": self.doc.redo() })),
            "play" => {
                self.start_play();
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
                let mut v = if self.hidden {
                    json!({ "window": "hidden", "note": "nothing is drawn without a window, so there are no live numbers. Use run_benchmark" })
                } else {
                    json!({ "window": "open", "recent": self.perf.stats(), "frame_limit": self.cap() })
                };
                merge(&mut v, self.picture());
                Ok(v)
            }
            "screenshot" => {
                self.last_hud = None;
                self.renderer.hurry();
                self.frame(true)?;
                // Reflections use the picture before, so there has to be one.
                self.frame(true)?;
                // Upscaling needs several frames, during which nothing in the game may move.
                let (view, time) = (self.view(), self.started.elapsed().as_secs_f32());
                let frames = if args["as_is"] == true { 0 } else { self.renderer.frames_to_settle() };
                // For checking upscaling: the camera slides to this place at so many metres a second, at 120 frames a second.
                let slide = args["sliding"].as_f64().unwrap_or(0.0) as f32 / 120.0;
                for i in (0..frames).rev() {
                    let view = View { eye: view.eye - view.rot * Vec3::X * slide * i as f32, ..view };
                    self.renderer.render(&view, time, self.doc.scene.environment.exposure)?;
                }
                let ui = args["with_interface"].as_bool().unwrap_or(false);
                let mut image = self.renderer.screenshot(ui)?;
                if args["full_size"] != true {
                    while image.width > 1600 {
                        image = image.half();
                    }
                }
                let png = image.png()?;
                if let Some(name) = args["save_as"].as_str() {
                    let folder = self.doc.root.join("reports");
                    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                    std::fs::write(folder.join(format!("{}.png", crate::assets::plain_name(name)?)), &png).map_err(|e| e.to_string())?;
                }
                Ok(json!({ "width": image.width, "height": image.height, "png": base64::prelude::BASE64_STANDARD.encode(png) }))
            }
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
            "blocks" => {
                let mut themes: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
                for b in crate::kit::all().filter(|b| !b.theme.is_empty() && args["theme"].as_str().is_none_or(|t| t == b.theme)) {
                    themes.entry(b.theme).or_default().push(json!(format!("{}: {}", b.name, b.about)));
                }
                Ok(json!(themes))
            }
            "starters" => Ok(json!(crate::starters::ALL.iter().map(|s| json!({ "game": s.name, "about": s.about, "style": s.style })).collect::<Vec<_>>())),
            "start_game" => {
                if self.doc.unsaved() && args["discard_changes"] != true {
                    return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
                }
                let starter = self.doc.start_game(text("game")?, args["style"].as_str(), args["title"].as_str(), args["name"].as_str())?;
                self.stop_play();
                self.look_from(starter);
                Ok(json!({ "made": self.doc.scene.name, "scene": self.doc.file, "objects": self.doc.scene.objects.len(), "how_it_plays": starter.about,
                    "next": "Look with take_screenshot, test with play and walk, change it with change_scene, and keep it with save_scene" }))
            }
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
                let (level, upscale) = (args["level"].as_str(), args["upscale"].as_str());
                let (rays, dlss) = (args["ray_tracing"].as_bool(), args["dlss"].as_bool());
                let reflex = args["reflex"].as_str().map(Reflex::parse).transpose()?;
                if level.is_none() && upscale.is_none() && rays.is_none() && reflex.is_none() && dlss.is_none() {
                    return Err("'level', 'upscale', 'dlss', 'ray_tracing' or 'reflex' is needed".into());
                }
                if dlss == Some(true) && self.renderer.dlss().is_none() {
                    return Err(self.renderer.dlss_problem().into());
                }
                if reflex.is_some_and(|r| r != Reflex::Off) && self.renderer.reflex().is_none() {
                    return Err("Reflex needs an NVIDIA graphics card, and Vulkan".into());
                }
                if rays == Some(true) && !self.renderer.can_trace() {
                    return Err("ray tracing needs a graphics card that can do it, and Vulkan".into());
                }
                let level = level.map(|l| Quality::parse(l).ok_or("the level must be low, medium, high or ultra")).transpose()?;
                let upscale = upscale.map(|u| Upscale::parse(u).ok_or("upscale must be off, native, quality, balanced or performance")).transpose()?;
                if let Some(q) = level {
                    self.renderer.set_quality(q);
                }
                if let Some(on) = dlss {
                    self.renderer.set_dlss(on);
                }
                if let Some(u) = upscale {
                    self.renderer.set_upscale(u);
                }
                if let Some(mode) = reflex {
                    self.renderer.set_reflex(mode);
                }
                if let Some(on) = rays {
                    self.renderer.set_rays(on);
                }
                Ok(json!({ "reflex": self.renderer.reflex(), "ray_tracing": self.renderer.options.rays, "quality": self.renderer.options.quality, "upscale": self.renderer.options.upscale, "dlss": self.renderer.dlss() == Some(true), "drawn_at": self.renderer.drawn_size() }))
            }
            "models" => {
                let all: Vec<Value> = self.doc.model_files().iter().map(|m| self.doc.model_info(m, false)).collect();
                Ok(json!(all))
            }
            "import_model" => {
                let how = Reading { scale: args["scale"].as_f64().unwrap_or(1.0) as f32, normals_down: args["directx_normals"] == true };
                self.doc.import_model(text("name")?, Path::new(text("path")?), how)
            }
            "import_animations" => self.doc.import_animations(text("model")?, Path::new(text("path")?), args["name"].as_str()),
            "import_material" => {
                self.doc.import_material(text("name")?, Path::new(text("folder")?), &args["settings"], args["directx_normals"] == true)
            }
            "materials" => Ok(json!(self.doc.material_files().iter().map(|m| self.doc.material_info(m)).collect::<Vec<_>>())),
            "import_style" => Ok(json!(self.doc.import_style(Path::new(text("path")?))?)),
            "close" => {
                if self.doc.unsaved() && args["discard_changes"] != true {
                    return Err("the open scene has unsaved changes. Save it first, or pass discard_changes: true".into());
                }
                el.exit();
                Ok(json!({ "closing": true }))
            }
            other => Err(format!("unknown command '{other}'")),
        }
    }
}

fn round(v: Vec3) -> [f32; 3] {
    v.to_array().map(|x| (x * 1000.0).round() / 1000.0)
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

fn hud(ui: &mut egui::Ui, s: &Stats, hint: bool, captured: bool, game: &Game) {
    let paint = ui.ctx().layer_painter(egui::LayerId::background());
    let screen = ui.ctx().content_rect();
    let shade = Color32::from_black_alpha(170);
    let text = |at: egui::Pos2, align: Align2, text: String, size: f32, color: Color32| {
        let font = FontId::proportional(size);
        paint.text(at + egui::vec2(1.0, 1.0), align, &text, font.clone(), shade);
        paint.text(at, align, text, font, color)
    };
    let big = text(pos2(20.0, 14.0), Align2::LEFT_TOP, format!("{:.0}", s.fps_average), 30.0, editor::INK);
    text(big.right_bottom() + egui::vec2(6.0, -5.0), Align2::LEFT_BOTTOM, "FPS".into(), 13.0, editor::MUTED);
    let low = format!("1% low {:.0}   ·   {:.2} ms", s.fps_1_percent_low, s.frame_ms_median);
    text(pos2(20.0, big.max.y), Align2::LEFT_TOP, low, 13.0, editor::MUTED);
    for t in game.world.texts.values() {
        let at = screen.min + screen.size() * egui::vec2(t.x, t.y);
        let [r, g, b] = t.color;
        text(at, Align2::CENTER_CENTER, t.text.clone(), t.size, Color32::from_rgb(r, g, b));
    }
    let c = screen.center();
    let kind = game.player.settings.kind;
    if kind.mouse_look() && game.camera.is_none() {
        paint.circle_filled(c, 2.6, shade);
        paint.circle_filled(c, 1.6, editor::INK);
    }
    if hint {
        let keys = if kind == PlayerKind::None {
            "F1 editor   ·   F11 full screen"
        } else if captured || !kind.mouse_look() {
            "WASD walk   ·   Shift run   ·   Space jump   ·   F1 editor   ·   Esc free the mouse"
        } else {
            "Click to look around   ·   F1 editor   ·   F11 full screen"
        };
        text(pos2(c.x, screen.max.y - 24.0), Align2::CENTER_BOTTOM, keys.into(), 14.0, editor::INK);
    }
}


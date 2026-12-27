//! Ties everything together: the window, input, playing, editing and requests from AI tools.

use crate::Args;
use crate::audio::Audio;
use crate::doc::{self, Doc};
use crate::editor::{self, Action, Editor, Facts};
use crate::perf::{Perf, Stats};
use crate::play::{Input, Play};
use crate::remote::{Link, Reply, Request};
use crate::render::{Renderer, View};
use crate::tray::{self, Tray, TrayEvent};
use base64::Engine as _;
use egui::{Align2, Color32, FontId, pos2};
use glam::{Quat, Vec2, Vec3};
use serde_json::{Value, json};
use std::collections::HashSet;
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
const PLAY_FOV: f32 = 72.0;
/// Time for the graphics card to reach full speed before a benchmark counts.
const WARM_UP: f32 = 1.5;

/// What can wake the engine besides the window itself.
#[derive(Debug)]
pub enum Wake {
    Request(Request),
    Tray(TrayEvent),
}

pub fn run(args: Args) -> Result<(), String> {
    let doc = Doc::open(&args.root, args.scene.as_deref())?;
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
        }
        self.renderer.set_offscreen(hidden);
        self.after_switch();
    }

    fn start_play(&mut self) {
        self.doc.commit();
        self.play = Some(Play::new(&self.doc.scene, &self.doc.library));
        self.seen.1 = 0;
        self.editor.flying = false;
        self.after_switch();
    }
    fn stop_play(&mut self) {
        self.play = None;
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
                    self.editor.flying = false;
                    self.capture(false);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if self.play.is_some() && self.bench.is_none() && state == ElementState::Pressed && !self.captured {
                    self.capture(true);
                }
                if self.play.is_none() && button == MouseButton::Right && state == ElementState::Released {
                    self.editor.flying = false;
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return };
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
                            self.capture(true);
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
        };
        if let Some(w) = &mut self.walk {
            input = w.input;
            w.input.jump = false;
            w.left -= dt;
        }
        if let Some(p) = &mut self.play {
            p.update(dt, if self.bench.is_some() { Input::default() } else { input });
            for s in p.sounds.drain(..) {
                if let Some(a) = &mut self.audio {
                    a.play(s);
                }
            }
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
            let _ = w.reply.send(Ok(self.player()));
        }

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

    fn view(&self) -> View {
        if let Some(b) = &self.bench {
            return self.route(b.age);
        }
        match &self.play {
            Some(p) => View { eye: p.eye(), rot: p.rot(), fov: PLAY_FOV.to_radians() },
            None => self.editor.view(),
        }
    }

    /// Bring the graphics card up to date with the scene.
    fn sync(&mut self) {
        if self.seen.0 != self.doc.assets_revision {
            self.seen = (self.doc.assets_revision, 0);
            let meshes: Vec<_> = self.doc.library.models.iter().map(|m| &m.1.mesh).collect();
            self.renderer.set_models(&meshes);
            self.renderer.set_style(&self.doc.style);
        }
        let changed = self.seen.1 != self.doc.revision;
        if changed {
            if self.seen.1 != 0
                && let Some(p) = &mut self.play
            {
                p.rebuild(&self.doc.scene, &self.doc.library);
            }
            self.seen.1 = self.doc.revision;
            self.renderer.set_environment(&self.doc.scene.environment, self.doc.room());
            let star = if self.doc.unsaved() { "*" } else { "" };
            self.window.set_title(&format!("{}{star}", self.doc.scene.name));
        }
        let moved = self.play.as_mut().is_some_and(|p| std::mem::take(&mut p.moved));
        if changed || moved {
            let poses = self.play.as_ref().map(Play::poses).unwrap_or_default();
            self.renderer.set_items(&self.doc.items(&poses));
            self.renderer.set_lights(&self.doc.lights(&poses));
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
        let out = if self.play.is_some() {
            let hint = !self.captured || self.playing_since.elapsed() < Duration::from_secs(8);
            let (stats, bench, captured) = (self.stats, self.bench.is_some(), self.captured);
            ctx.run_ui(raw, |ui| hud(ui, &stats, hint && !bench, captured))
        } else {
            let facts = Facts {
                perf: &self.perf,
                stats: self.stats,
                gpu: self.renderer.gpu_times,
                triangles: self.renderer.triangles,
                draw_calls: self.renderer.draw_calls,
                adapter: &self.renderer.adapter_name,
                note: self.note.as_ref().map(|n| n.0.as_str()),
            };
            let (editor, doc) = (&mut self.editor, &mut self.doc);
            // The closure may run twice, so what it asks for is only kept from the last time.
            ctx.run_ui(raw, |ui| actions = editor.show(ui, doc, &facts))
        };
        if !self.captured && !self.hidden {
            self.egui.handle_platform_output(&self.window, out.platform_output);
        }
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        self.renderer.set_ui(out.textures_delta, jobs, out.pixels_per_point);
        for a in actions {
            match a {
                Action::Play => {
                    self.start_play();
                    self.capture(true);
                }
                Action::Note(n) => self.note = Some((n, now)),
            }
        }
        if self.play.is_none() {
            self.sync();
        }
    }

    // Benchmark

    fn start_bench(&mut self, seconds: f32, reply: Option<Reply>) {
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
            fov: PLAY_FOV.to_radians(),
        }
    }

    fn bench_frame(&mut self, real: f32, cpu: f32, drawn: bool) {
        let Some(b) = &mut self.bench else { return };
        b.age += real;
        if b.age > WARM_UP && drawn {
            b.perf.add(real, cpu);
        }
        if b.age < WARM_UP + b.seconds {
            return;
        }
        let Some(b) = self.bench.take() else { return };
        let report = self.report(b.perf.stats());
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

    fn report(&self, stats: Stats) -> Result<Value, String> {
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
            "gpu_ms": { "scene": g.scene, "bloom": g.bloom, "finish": g.finish, "total": g.scene + g.bloom + g.finish },
            "draw_calls": self.renderer.draw_calls,
            "triangles": self.renderer.triangles,
        })
    }

    // Requests from AI tools

    fn player(&self) -> Value {
        self.play.as_ref().map_or(Value::Null, |p| {
            json!({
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
                if let Some(p) = &mut self.play {
                    if let Some(yaw) = n("yaw") {
                        p.yaw = yaw.to_radians().rem_euclid(std::f32::consts::TAU);
                    }
                    if let Some(pitch) = n("pitch") {
                        p.pitch = pitch.to_radians().clamp(-1.55, 1.55);
                    }
                }
                let input = Input {
                    walk: Vec2::new(n("right").unwrap_or(0.0), n("forward").unwrap_or(0.0)).clamp_length_max(1.0),
                    run: r.args["run"] == true,
                    jump: r.args["jump"] == true,
                };
                let left = n("seconds").unwrap_or(1.0).clamp(0.0, 30.0);
                self.walk = Some(Walk { input, left, reply: r.reply });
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
                    "environment": s.environment, "objects": objects,
                }))
            }
            "object" => {
                let id = id(&args["id"])?;
                Ok(json!(self.doc.scene.get(id).ok_or(format!("there is no object with the id {id}"))?))
            }
            "apply" => {
                let ops = args["ops"].as_array().ok_or("'ops' must be a list")?;
                // Load models first, so that objects can take their real size.
                for name in ops.iter().filter_map(|o| o["object"]["model"].as_str()) {
                    let folder = self.doc.root.join("models");
                    if self.doc.library.need(&folder, name)? {
                        self.doc.assets_revision += 1;
                    }
                }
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
                if let Some(p) = &mut self.play {
                    p.place(self.editor.eye - Vec3::Y * 1.65);
                    (p.yaw, p.pitch) = (self.editor.yaw, self.editor.pitch);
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
                self.frame(true)?;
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
            "models" => {
                let all: Vec<Value> = self.doc.model_files().iter().map(|m| self.doc.model_info(m, false)).collect();
                Ok(json!(all))
            }
            "import_model" => self.doc.import_model(text("name")?, Path::new(text("path")?)),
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

fn hud(ui: &mut egui::Ui, s: &Stats, hint: bool, captured: bool) {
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
    let c = screen.center();
    paint.circle_filled(c, 2.6, shade);
    paint.circle_filled(c, 1.6, editor::INK);
    if hint {
        let keys = if captured {
            "WASD walk   ·   Shift run   ·   Space jump   ·   F1 editor   ·   Esc free the mouse"
        } else {
            "Click to look around   ·   F1 editor   ·   F11 full screen"
        };
        text(pos2(c.x, screen.max.y - 24.0), Align2::CENTER_BOTTOM, keys.into(), 14.0, editor::INK);
    }
}


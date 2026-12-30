//! The one icon in the system tray, and the window behind it. AI tools use engines without a window, often several
//! at once, so this is how a person sees what they are doing, looks inside, and stops them.
//!
//! It is a small program of its own, started by the first engine in the background and gone soon after the last one.
//! It only touches the graphics card while its window is open.

/// The number of the icon that `build.rs` puts into the program.
#[cfg(windows)]
const ICON: u16 = 1;

/// The icons for the title bar and the taskbar. Each size has its own drawing, so none is scaled here.
#[cfg(windows)]
pub fn dress(window: &winit::window::Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    let scale = window.scale_factor();
    let icon = |side: f64| {
        let side = (side * scale).round() as u32;
        Icon::from_resource(ICON, Some(winit::dpi::PhysicalSize::new(side, side))).ok()
    };
    window.set_window_icon(icon(16.0));
    window.set_taskbar_icon(icon(32.0));
}

#[cfg(not(windows))]
pub fn dress(_: &winit::window::Window) {}

#[cfg(not(windows))]
pub fn call() {}

#[cfg(not(windows))]
pub fn run() {
    eprintln!("there is no tray icon on this system yet");
}

/// Make sure that the icon is there.
#[cfg(windows)]
pub fn call() {
    if let Err(e) = hub::start() {
        eprintln!("no tray icon: {e}");
    }
}

#[cfg(windows)]
pub fn run() {
    if let Err(e) = hub::run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod hub {
    use super::{ICON, dress};
    use crate::editor::{self, ACCENT, GROUND, HOT, INK, LINE, MUTED};
    use crate::pc::{self, Load, Meter, Steady};
    use crate::remote;
    use crate::runs::{self, Entry, Settings};
    use base64::Engine as _;
    use egui::{Align2, Color32, FontId, Frame, Label, Margin, RichText, Sense, Stroke, StrokeKind, TextureHandle, Vec2, vec2};
    use serde_json::Value;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use winit::application::ApplicationHandler;
    use winit::dpi::LogicalSize;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use winit::window::{Window, WindowId};

    /// The icon stays for a moment, in case the next test starts right away.
    const LINGER: Duration = Duration::from_secs(5);
    const CARD: f32 = 304.0;
    const GAP: f32 = 12.0;

    /// Start the program of the icon, unless it runs.
    pub fn start() -> Result<(), String> {
        let home = runs::home().ok_or("this PC has no folder for its user")?;
        let Some(lock) = runs::grab(&home.join("tray.lock")) else { return Ok(()) };
        // From a copy, so that nobody has to wait for the icon before they can build the engine again.
        // The place never changes, because Windows remembers by it whether the person wants to see the icon.
        let (own, copy) = (std::env::current_exe().map_err(|e| e.to_string())?, home.join("Railshot.exe"));
        let about = |p: &Path| std::fs::metadata(p).and_then(|m| Ok((m.len(), m.modified()?))).ok();
        if about(&own) != about(&copy) {
            std::fs::copy(&own, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
        }
        drop(lock);
        pc::keep_output();
        use std::os::windows::process::CommandExt;
        Command::new(&copy)
            .arg("--tray")
            .current_dir(&home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // No console window.
            .spawn()
            .map(drop)
            .map_err(|e| format!("{}: {e}", copy.display()))
    }

    #[derive(Debug)]
    enum Wake {
        Engines(Vec<Entry>),
        Load(Load),
        Glance(u32, Result<Value, String>),
        Open,
        HideAll,
        StopAll,
        Gone,
    }

    /// What the person asks for in the window.
    enum Ask {
        Open(Entry),
        Stop(Entry),
        AtOnce(usize),
    }

    pub fn run() -> Result<(), String> {
        let home = runs::home().ok_or("this PC has no folder for its user")?;
        let Some(_only) = runs::grab(&home.join("tray.lock")) else { return Ok(()) };
        let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
        let proxy = events.create_proxy();
        let watched = Arc::new(AtomicBool::new(false));
        let (p, w) = (proxy.clone(), watched.clone());
        std::thread::spawn(move || watch(&p, &w));
        let mut hub = Hub { proxy, watched, tray: None, screen: None, panel: Panel::default() };
        events.run_app(&mut hub).map_err(|e| e.to_string())
    }

    /// Looks after the engines and the PC, on a thread of its own.
    fn watch(proxy: &EventLoopProxy<Wake>, watched: &AtomicBool) {
        let mut meter = Meter::new();
        let mut steady = Steady::default();
        let (mut before, mut in_use_before) = (vec![], false);
        let (mut last_engine, mut last_load) = (Instant::now(), Instant::now());
        let asked: Arc<Mutex<HashSet<u32>>> = Arc::default();
        loop {
            let all = runs::running();
            if all.iter().any(|e| e.background) {
                last_engine = Instant::now();
            } else if last_engine.elapsed() > LINGER {
                let _ = proxy.send_event(Wake::Gone);
                return;
            }
            if last_load.elapsed() >= pc::LOOK_EVERY {
                last_load = Instant::now();
                let processor = meter.as_mut().map_or(0.0, Meter::processor);
                let (load, busy) = pc::judge(&meter.as_mut().map(Meter::graphics).unwrap_or_default(), pc::fullscreen());
                // Playing in one of our own windows is a game too.
                let busy = steady.add(busy) || all.iter().any(|e| e.open && e.playing);
                let load = Load { time: runs::clock(), in_use: busy, processor_percent: processor, ..load };
                if let Some(h) = runs::home() {
                    let _ = runs::write(&h.join("pc.json"), &load);
                }
                if watched.load(Relaxed) || busy != in_use_before {
                    let _ = proxy.send_event(Wake::Load(load));
                }
                in_use_before = busy;
            }
            if watched.load(Relaxed) {
                for e in all.iter().filter(|e| e.waiting.is_none()) {
                    let Some(port) = e.port else { continue };
                    if !asked.lock().is_ok_and(|mut a| a.insert(e.pid)) {
                        continue; // It has not answered yet.
                    }
                    let (pid, token, proxy, asked) = (e.pid, e.token.clone(), proxy.clone(), asked.clone());
                    std::thread::spawn(move || {
                        let answer = remote::ask(port, &token, "glance", Duration::from_secs(200));
                        if let Ok(mut a) = asked.lock() {
                            a.remove(&pid);
                        }
                        let _ = proxy.send_event(Wake::Glance(pid, answer));
                    });
                }
            }
            if all != before {
                before = all.clone();
                let _ = proxy.send_event(Wake::Engines(all));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    struct Hub {
        proxy: EventLoopProxy<Wake>,
        /// The window is open, so the watcher should ask for pictures.
        watched: Arc<AtomicBool>,
        tray: Option<TrayIcon>,
        screen: Option<Screen>,
        panel: Panel,
    }

    impl Hub {
        fn icon(&self, scale: f64) -> Result<TrayIcon, String> {
            let menu = Menu::new();
            let mut known = vec![];
            for (name, event) in [("Show what is running", 0), ("Hide all windows", 1), ("Stop everything", 2)] {
                let item = MenuItem::new(name, true, None);
                menu.append(&item).map_err(|e| e.to_string())?;
                known.push((item.id().clone(), event));
            }
            let side = (16.0 * scale).round() as u32;
            let icon = Icon::from_resource(ICON, Some((side, side))).map_err(|e| e.to_string())?;
            let tray = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip("Railshot")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(|e| e.to_string())?;
            let clicks = self.proxy.clone();
            TrayIconEvent::set_event_handler(Some(move |e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    let _ = clicks.send_event(Wake::Open);
                }
            }));
            let proxy = self.proxy.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                if let Some((_, event)) = known.iter().find(|k| k.0 == e.id) {
                    let _ = proxy.send_event([Wake::Open, Wake::HideAll, Wake::StopAll].into_iter().nth(*event).unwrap_or(Wake::Open));
                }
            })));
            Ok(tray)
        }

        fn open(&mut self, el: &ActiveEventLoop) {
            if self.screen.is_none() {
                match Screen::new(el) {
                    Ok(s) => self.screen = Some(s),
                    Err(e) => return eprintln!("{e}"),
                }
                self.panel.at_once = Settings::load().at_once();
                self.watched.store(true, Relaxed);
            }
            if let Some(s) = &self.screen {
                s.window.set_minimized(false);
                s.window.focus_window();
                s.window.request_redraw();
            }
        }

        fn close(&mut self) {
            self.watched.store(false, Relaxed);
            self.panel.tests.values_mut().for_each(|t| t.picture = None);
            self.screen = None;
        }

        fn draw(&mut self) {
            let Some(s) = &mut self.screen else { return };
            match s.draw(&mut self.panel) {
                Ok(asks) => asks.into_iter().for_each(|a| self.act(a)),
                Err(e) => {
                    eprintln!("{e}");
                    self.close();
                }
            }
        }

        fn act(&mut self, ask: Ask) {
            match ask {
                Ask::Open(e) => {
                    pc::let_forward(e.pid);
                    tell(&e, "show");
                }
                Ask::Stop(e) => {
                    stop(&e);
                    if let Some(t) = self.panel.tests.get_mut(&e.pid) {
                        t.stopping = true;
                    }
                }
                Ask::AtOnce(n) => {
                    self.panel.at_once = n;
                    if let Err(e) = (Settings { at_once: Some(n) }).save() {
                        eprintln!("{e}");
                    }
                }
            }
        }
    }

    /// Without waiting for the answer: the engine may be busy.
    fn tell(e: &Entry, command: &'static str) {
        let (Some(port), token) = (e.port, e.token.clone()) else { return };
        std::thread::spawn(move || remote::ask(port, &token, command, Duration::from_secs(200)));
    }
    fn stop(e: &Entry) {
        // An engine that is busy sees the note, and one that is free hears the command sooner.
        runs::ask_to_stop(e);
        tell(e, "quit");
    }

    impl ApplicationHandler<Wake> for Hub {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            el.set_control_flow(ControlFlow::Wait);
            if self.tray.is_none() {
                let scale = el.primary_monitor().map_or(1.0, |m| m.scale_factor());
                self.tray = self.icon(scale).map_err(|e| eprintln!("no tray icon: {e}")).ok();
            }
            if std::env::args().any(|a| a == "--show") {
                self.open(el);
            }
        }
        fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
            match wake {
                Wake::Engines(all) => {
                    self.panel.engines(all);
                    if let Some(t) = &self.tray {
                        let _ = t.set_tooltip(Some(format!("Railshot: {}. Click to look", self.panel.count())));
                    }
                }
                Wake::Load(l) => self.panel.load = l,
                Wake::Glance(pid, answer) => {
                    if let (Some(s), Some(t)) = (&self.screen, self.panel.tests.get_mut(&pid)) {
                        t.glance(answer, &s.ctx, pid);
                    }
                }
                Wake::Open => return self.open(el),
                Wake::HideAll => self.panel.list.iter().filter(|e| e.background && e.open).for_each(|e| tell(e, "hide")),
                Wake::StopAll => self.panel.list.iter().filter(|e| e.background).for_each(stop),
                Wake::Gone => return el.exit(),
            }
            if let Some(s) = &self.screen {
                s.window.request_redraw();
            }
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            let Some(s) = &mut self.screen else { return };
            if s.egui.on_window_event(&s.window, &event).repaint {
                s.window.request_redraw();
            }
            match event {
                WindowEvent::CloseRequested => self.close(),
                WindowEvent::Resized(size) => s.resize(size.width, size.height),
                WindowEvent::RedrawRequested => self.draw(),
                _ => {}
            }
        }
    }

    /// The window and its own small piece of the graphics card.
    struct Screen {
        window: Arc<Window>,
        ctx: egui::Context,
        egui: egui_winit::State,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        paint: Paint,
    }

    struct Paint {
        device: wgpu::Device,
        queue: wgpu::Queue,
        renderer: egui_wgpu::Renderer,
    }

    impl Paint {
        fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Self, String> {
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            }))
            .map_err(|e| e.to_string())?;
            let renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
            Ok(Self { device, queue, renderer })
        }
        fn draw(&mut self, target: &wgpu::Texture, ctx: &egui::Context, out: egui::FullOutput) {
            let mut textures = out.textures_delta;
            for (id, deltas) in std::mem::take(&mut textures.set) {
                for delta in deltas {
                    self.renderer.update_texture(&self.device, &self.queue, id, &delta);
                }
            }
            let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [target.width(), target.height()], pixels_per_point: out.pixels_per_point };
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let extra = self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen);
            let view = target.create_view(&Default::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut pass, &jobs, &screen);
            drop(pass);
            self.queue.submit(extra.into_iter().chain([encoder.finish()]));
            for id in std::mem::take(&mut textures.free) {
                self.renderer.free_texture(&id);
            }
        }
    }

    fn card() -> wgpu::Instance {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        wgpu::Instance::new(desc)
    }

    impl Screen {
        fn new(el: &ActiveEventLoop) -> Result<Self, String> {
            let attributes = Window::default_attributes()
                .with_title("Railshot")
                .with_inner_size(LogicalSize::new(3.0 * CARD + 4.0 * GAP + 16.0, 640.0))
                .with_min_inner_size(LogicalSize::new(CARD + 2.0 * GAP + 16.0, 320.0));
            let window = Arc::new(el.create_window(attributes).map_err(|e| e.to_string())?);
            dress(&window);
            let instance = card();
            let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() }))
                .map_err(|e| e.to_string())?;
            let size = window.inner_size();
            let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("the graphics card can't draw to this window")?;
            if let Some(plain) = surface.get_capabilities(&adapter).formats.iter().find(|f| !f.is_srgb()) {
                config.format = *plain;
            }
            config.present_mode = wgpu::PresentMode::Fifo;
            let paint = Paint::new(&adapter, config.format)?;
            surface.configure(&paint.device, &config);
            let ctx = egui::Context::default();
            editor::dress(&ctx);
            let again = window.clone();
            ctx.set_request_repaint_callback(move |r| {
                if r.delay.is_zero() {
                    again.request_redraw();
                }
            });
            let egui = egui_winit::State::new(ctx.clone(), ctx.viewport_id(), &window, None, None, Some(8192));
            Ok(Self { window, ctx, egui, surface, config, paint })
        }

        fn resize(&mut self, width: u32, height: u32) {
            if width > 0 && height > 0 {
                (self.config.width, self.config.height) = (width, height);
                self.surface.configure(&self.paint.device, &self.config);
                self.window.request_redraw();
            }
        }

        fn draw(&mut self, panel: &mut Panel) -> Result<Vec<Ask>, String> {
            use wgpu::CurrentSurfaceTexture as C;
            let output = match self.surface.get_current_texture() {
                C::Success(t) | C::Suboptimal(t) => t,
                C::Lost | C::Outdated => {
                    self.surface.configure(&self.paint.device, &self.config);
                    self.window.request_redraw();
                    return Ok(vec![]);
                }
                _ => return Ok(vec![]),
            };
            let raw = self.egui.take_egui_input(&self.window);
            let mut asks = vec![];
            let mut out = self.ctx.run_ui(raw, |ui| asks = panel.show(ui));
            self.egui.handle_platform_output(&self.window, std::mem::take(&mut out.platform_output));
            self.paint.draw(&output.texture, &self.ctx, out);
            self.paint.queue.present(output);
            Ok(asks)
        }
    }

    #[derive(Default)]
    struct Test {
        picture: Option<TextureHandle>,
        doing: String,
        scene: String,
        recent: Vec<(u64, String)>,
        errors: u64,
        /// When the last answer came, to count the seconds in `recent` on.
        heard: Option<Instant>,
        /// The person has pressed Stop.
        stopping: bool,
    }

    impl Test {
        fn glance(&mut self, answer: Result<Value, String>, ctx: &egui::Context, pid: u32) {
            let Ok(v) = answer else { return };
            let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
            (self.doing, self.scene, self.errors, self.heard) = (text("doing"), text("scene"), v["errors"].as_u64().unwrap_or(0), Some(Instant::now()));
            self.recent = v["recent"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_u64()?, r[1].as_str()?.to_string()))).collect();
            let png = v["png"].as_str().and_then(|p| base64::prelude::BASE64_STANDARD.decode(p).ok());
            if let Some(i) = png.and_then(|p| image::load_from_memory(&p).ok()) {
                let i = i.to_rgba8();
                let i = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
                match &mut self.picture {
                    Some(p) => p.set(i, Default::default()),
                    None => self.picture = Some(ctx.load_texture(format!("test {pid}"), i, Default::default())),
                }
            }
        }
    }

    #[derive(Default)]
    struct Panel {
        list: Vec<Entry>,
        tests: HashMap<u32, Test>,
        load: Load,
        at_once: usize,
    }

    impl Panel {
        fn engines(&mut self, all: Vec<Entry>) {
            self.tests.retain(|pid, _| all.iter().any(|e| e.pid == *pid));
            for e in &all {
                self.tests.entry(e.pid).or_default();
            }
            self.list = all;
        }

        fn count(&self) -> String {
            let waiting = self.list.iter().filter(|e| e.waiting.is_some()).count();
            let running = self.list.len() - waiting;
            let tests = match running {
                0 => "nothing is running".into(),
                1 => "1 test is running".into(),
                n => format!("{n} tests are running"),
            };
            if waiting > 0 { format!("{tests}, {waiting} waiting") } else { tests }
        }

        fn show(&self, ui: &mut egui::Ui) -> Vec<Ask> {
            let mut asks = vec![];
            egui::Panel::top("top").frame(Frame::new().fill(GROUND).inner_margin(Margin::same(GAP as i8))).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let count = self.count();
                    let mut letters = count.chars();
                    let count = letters.next().map(|c| c.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default();
                    ui.label(RichText::new(count).color(INK).heading());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("+").clicked() && self.at_once < 16 {
                            asks.push(Ask::AtOnce(self.at_once + 1));
                        }
                        ui.label(RichText::new(self.at_once.to_string()).color(INK));
                        if ui.button("-").clicked() && self.at_once > 1 {
                            asks.push(Ask::AtOnce(self.at_once - 1));
                        }
                        ui.label(RichText::new("At most at once").color(MUTED));
                    });
                });
                let (words, color) = self.pace();
                ui.label(RichText::new(words).color(color));
            });
            egui::CentralPanel::default().frame(Frame::new().fill(editor::PANEL).inner_margin(Margin::same(GAP as i8))).show(ui, |ui| {
                if self.list.is_empty() {
                    ui.centered_and_justified(|ui| ui.label(RichText::new("No AI tool is testing anything right now").color(MUTED)));
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                    let columns = (((ui.available_width() + GAP) / (CARD + GAP)) as usize).max(1);
                    for row in self.list.chunks(columns) {
                        ui.horizontal_top(|ui| row.iter().for_each(|e| self.card(ui, e, &mut asks)));
                    }
                });
            });
            asks
        }

        /// How much of the PC the tests may use now.
        fn pace(&self) -> (String, Color32) {
            if self.list.iter().any(|e| e.open && e.playing) {
                return ("You are playing, so the other tests hold back".into(), HOT);
            }
            if self.load.in_use {
                let who = self.load.heaviest.trim_end_matches(".exe");
                return (format!("{who} is using the graphics card, so the tests hold back"), HOT);
            }
            ("In the background, behind everything else on this PC".into(), MUTED)
        }

        fn card(&self, ui: &mut egui::Ui, e: &Entry, asks: &mut Vec<Ask>) {
            let none = Test::default();
            let t = self.tests.get(&e.pid).unwrap_or(&none);
            let project = e.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Frame::new().fill(GROUND).stroke(Stroke::new(1.0, LINE)).show(ui, |ui| {
                ui.set_width(CARD);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                ui.vertical(|ui| {
                    let (place, seen) = ui.allocate_exact_size(vec2(CARD, CARD * 9.0 / 16.0), if e.port.is_some() { Sense::click() } else { Sense::hover() });
                    match &t.picture {
                        Some(p) => {
                            // The whole picture, whatever its shape.
                            let size = p.resolution_vec2();
                            let size = size * (place.width() / size.x).min(place.height() / size.y);
                            let all = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            ui.painter().image(p.id(), egui::Rect::from_center_size(place.center(), size), all, Color32::WHITE);
                        }
                        None => {
                            let why = if e.waiting.is_some() {
                                "Waiting for a free place"
                            } else if e.measures || t.doing.contains("easur") {
                                "No picture while speed is measured"
                            } else {
                                "The picture is on its way"
                            };
                            ui.painter().text(place.center(), Align2::CENTER_CENTER, why, FontId::proportional(13.0), MUTED);
                        }
                    }
                    if seen.hovered() && e.port.is_some() {
                        ui.painter().rect_stroke(place, 0.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if seen.clicked() {
                        asks.push(Ask::Open(e.clone()));
                    }
                    Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_width(CARD - 20.0);
                        ui.vertical(|ui| {
                            let line = |ui: &mut egui::Ui, text: RichText| ui.add(Label::new(text).truncate());
                            let title = if e.about.is_empty() { &e.name } else { &e.about };
                            line(ui, RichText::new(title).color(INK).size(15.0)).on_hover_text(title);
                            let from: Vec<&str> = [e.name.as_str(), &t.scene, &project, &e.by].into_iter().filter(|w| !w.is_empty() && *w != title).collect();
                            line(ui, RichText::new(from.join("   ·   ")).color(MUTED).small());
                            let doing = match (&e.waiting, t.stopping) {
                                (_, true) => "Stopping",
                                (Some(why), _) => why,
                                _ if e.measures => "Measuring speed, or waiting for its turn",
                                _ if t.doing.is_empty() => "Running",
                                _ => &t.doing,
                            };
                            line(ui, RichText::new(doing).color(HOT));
                            // Three lines, always, so that cards are equally high.
                            let more = t.heard.map_or(0, |h| h.elapsed().as_secs());
                            for i in 0..3 {
                                let text = t.recent.get(i).map_or(String::new(), |(ago, what)| format!("{what}, {}", ago_in_words(ago + more)));
                                line(ui, RichText::new(text).color(MUTED).small());
                            }
                            ui.horizontal(|ui| {
                                if ui.add_enabled(e.port.is_some(), egui::Button::new(if e.open { "Show" } else { "Open" })).clicked() {
                                    asks.push(Ask::Open(e.clone()));
                                }
                                // A window that the person started is theirs to close.
                                if e.background && ui.button("Stop").on_hover_text("Unsaved changes go into a file of their own").clicked() {
                                    asks.push(Ask::Stop(e.clone()));
                                }
                                if t.errors > 0 {
                                    let s = if t.errors == 1 { "" } else { "s" };
                                    ui.label(RichText::new(format!("{} script error{s}", t.errors)).color(ACCENT));
                                }
                            });
                        });
                    });
                });
            });
        }
    }

    fn ago_in_words(seconds: u64) -> String {
        match seconds {
            0..5 => "just now".into(),
            5..100 => format!("{seconds} s ago"),
            _ => format!("{} min ago", seconds / 60),
        }
    }
}

//! The one icon in the system tray, for all engines without a window. AI tools often use several at once, so this is
//! how a person sees what they are doing, looks inside, and stops them. What its window shows is in `railshot_front::tray`.
//!
//! It is a small program of its own, started by the first engine in the background and gone soon after the last one.
//! It only touches the graphics card while its window is open.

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
    use crate::pc::{self, Load, Meter, Steady};
    use crate::runs::{self, Entry, Settings};
    use railshot_front::tray::{Flyout, SIZE, Want, count};
    use railshot_front::window::{Asks, Screen, Shape, attributes, to_front};
    use railshot_front::{pc as own, watch};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    use tray_icon::{Icon, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use winit::application::ApplicationHandler;
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use winit::platform::windows::WindowAttributesExtWindows;
    use winit::window::{WindowId, WindowLevel};

    /// The number of the icon that `build.rs` puts into the program.
    const ICON: u16 = 1;
    /// The icon stays for a moment, in case the next test starts right away.
    const LINGER: Duration = Duration::from_secs(5);
    const WINDOW: Shape = Shape {
        title: "What AI is doing",
        size: SIZE,
        flexible: false,
    };

    /// Start the program of the icon, unless it runs.
    pub fn start() -> Result<(), String> {
        let home = runs::home().ok_or("this PC has no folder for its user")?;
        let Some(lock) = runs::grab(&home.join("tray.lock")) else {
            return Ok(());
        };
        // From a copy, so that nobody has to wait for the icon before they can build the engine again.
        // The place never changes, because Windows remembers by it whether the person wants to see the icon.
        let (own, copy) = (
            std::env::current_exe().map_err(|e| e.to_string())?,
            home.join("Railshot.exe"),
        );
        let about = |p: &Path| {
            std::fs::metadata(p)
                .and_then(|m| Ok((m.len(), m.modified()?)))
                .ok()
        };
        if about(&own) != about(&copy) {
            std::fs::copy(&own, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
        }
        drop(lock);
        pc::keep_output();
        use std::os::windows::process::CommandExt;
        Command::new(&copy)
            .arg("--tray")
            .arg("--of")
            .arg(&own)
            .current_dir(&home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // No console window.
            .spawn()
            .map(drop)
            .map_err(|e| format!("{}: {e}", copy.display()))
    }

    enum Wake {
        Engines(Vec<Entry>),
        Load(Load),
        /// The icon was pressed. This is the middle of its upper edge.
        Press(PhysicalPosition<f64>),
        Paint(Duration),
        Gone,
    }

    pub fn run() -> Result<(), String> {
        let home = runs::home().ok_or("this PC has no folder for its user")?;
        let Some(_only) = runs::grab(&home.join("tray.lock")) else {
            return Ok(());
        };
        let events = EventLoop::<Wake>::with_user_event()
            .build()
            .map_err(|e| e.to_string())?;
        let proxy = events.create_proxy();
        let p = proxy.clone();
        std::thread::spawn(move || watch(&p));
        let args: Vec<String> = std::env::args().collect();
        let engine = args
            .iter()
            .position(|a| a == "--of")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from);
        let mut hub = Hub {
            proxy,
            engine,
            tray: None,
            open: None,
            closed: None,
            next: None,
            engines: vec![],
            load: Load::default(),
        };
        events.run_app(&mut hub).map_err(|e| e.to_string())
    }

    /// Looks after the engines and the PC, on a thread of its own.
    fn watch(proxy: &EventLoopProxy<Wake>) {
        let mut meter = Meter::new();
        let mut steady = Steady::default();
        let (mut before, mut in_use_before) = (vec![], false);
        let (mut last_engine, mut last_load) = (Instant::now(), Instant::now());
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
                let (load, busy) = pc::judge(
                    &meter.as_mut().map(Meter::graphics).unwrap_or_default(),
                    pc::fullscreen(),
                );
                // Playing in one of our own windows is a game too.
                let busy = steady.add(busy) || all.iter().any(|e| e.open && e.playing);
                let load = Load {
                    time: runs::clock(),
                    in_use: busy,
                    processor_percent: processor,
                    ..load
                };
                if let Some(h) = runs::home() {
                    let _ = runs::write(&h.join("pc.json"), &load);
                }
                if busy != in_use_before {
                    let _ = proxy.send_event(Wake::Load(load));
                }
                in_use_before = busy;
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
        /// The engine that this is a copy of.
        engine: Option<PathBuf>,
        tray: Option<TrayIcon>,
        open: Option<(Screen, Flyout)>,
        /// When the window closed by itself, because something else was pressed.
        closed: Option<Instant>,
        /// When the window has to be painted again.
        next: Option<Instant>,
        engines: Vec<Entry>,
        load: Load,
    }

    impl Hub {
        fn icon(&self, scale: f64) -> Result<TrayIcon, String> {
            let side = (16.0 * scale).round() as u32;
            let icon = Icon::from_resource(ICON, Some((side, side))).map_err(|e| e.to_string())?;
            let tray = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip("Railshot")
                .build()
                .map_err(|e| e.to_string())?;
            let presses = self.proxy.clone();
            // Both buttons open the same window. It has everything that a menu would have.
            TrayIconEvent::set_event_handler(Some(move |e| {
                if let TrayIconEvent::Click {
                    button_state: MouseButtonState::Up,
                    rect,
                    ..
                } = e
                {
                    let _ = presses.send_event(Wake::Press(PhysicalPosition::new(
                        rect.position.x + rect.size.width as f64 * 0.5,
                        rect.position.y,
                    )));
                }
            }));
            Ok(tray)
        }

        /// Above the icon, or below it where the taskbar is at the top, and always whole on the screen.
        fn open(&mut self, el: &ActiveEventLoop, icon: Option<PhysicalPosition<f64>>) {
            let on = |p: PhysicalPosition<f64>| {
                el.available_monitors().find(|m| {
                    let (at, size) = (m.position(), m.size());
                    (at.x as f64..(at.x + size.width as i32) as f64).contains(&p.x)
                        && (at.y as f64..(at.y + size.height as i32) as f64).contains(&p.y)
                })
            };
            let mut shape = attributes(el, &WINDOW)
                .with_skip_taskbar(true)
                .with_window_level(WindowLevel::AlwaysOnTop);
            if let Some(m) = icon.and_then(on).or_else(|| el.primary_monitor()) {
                let (at, all, scale) = (m.position(), m.size(), m.scale_factor());
                let (wide, gap) = (SIZE.x as f64 * scale, 12.0 * scale);
                // Lower on a small screen, so that it ends above the taskbar. Its list scrolls.
                let high = (SIZE.y as f64 * scale)
                    .min(all.height as f64 - 48.0 * scale - 2.0 * gap)
                    .max(360.0 * scale);
                let (left, top, right, bottom) = (
                    at.x as f64,
                    at.y as f64,
                    at.x as f64 + all.width as f64,
                    at.y as f64 + all.height as f64,
                );
                let icon = icon.unwrap_or(PhysicalPosition::new(right, bottom - 48.0 * scale));
                let x = (icon.x - wide * 0.5)
                    .min(right - wide - gap)
                    .max(left + gap);
                let y = if icon.y < top + all.height as f64 * 0.5 {
                    icon.y + 48.0 * scale
                } else {
                    icon.y - high - gap
                };
                shape = shape
                    .with_inner_size(PhysicalSize::new(wide, high))
                    .with_position(PhysicalPosition::new(
                        x,
                        y.min(bottom - high - gap).max(top + gap),
                    ));
            }
            let proxy = self.proxy.clone();
            match Screen::new(el, shape, move |d| drop(proxy.send_event(Wake::Paint(d)))) {
                Ok(s) => {
                    self.open = Some((s, Flyout::new(Settings::load().at_once())));
                    self.tell();
                    // Windows never asks a window that can't be seen yet to paint itself.
                    self.draw();
                }
                Err(e) => eprintln!("{e}"),
            }
        }

        fn close(&mut self) {
            (self.open, self.next) = (None, None);
        }

        /// What holds the tests back.
        fn tell(&mut self) {
            let Some((s, f)) = &mut self.open else { return };
            let playing = self.engines.iter().any(|e| e.open && e.playing);
            f.busy = if playing {
                Some(String::new())
            } else {
                self.load
                    .in_use
                    .then(|| self.load.heaviest.trim_end_matches(".exe").to_string())
            };
            s.window.request_redraw();
        }

        fn draw(&mut self) {
            let Some((s, f)) = &mut self.open else { return };
            let mut asks = Asks::default();
            let painted = s.draw(f, &WINDOW, &mut asks);
            let wants = std::mem::take(&mut f.wants);
            if let Err(e) = &painted {
                eprintln!("{e}");
            }
            let done = wants
                .iter()
                .any(|w| matches!(w, Want::Show(_) | Want::Railshot));
            wants.into_iter().for_each(|w| self.act(w));
            if asks.close || done || painted.is_err() {
                self.close();
            }
        }

        fn act(&self, want: Want) {
            match want {
                Want::Show(e) => {
                    pc::let_forward(e.pid);
                    watch::tell(&e, "show");
                }
                Want::Stop(e) => watch::stop(&e),
                Want::HideAll => own::engines()
                    .iter()
                    .filter(|e| e.background && e.open)
                    .for_each(|e| watch::tell(e, "hide")),
                Want::StopAll => own::engines()
                    .iter()
                    .filter(|e| e.background)
                    .for_each(watch::stop),
                Want::AtOnce(n) => {
                    if let Err(e) = (Settings { at_once: Some(n) }).save() {
                        eprintln!("{e}");
                    }
                }
                Want::Railshot => self.railshot(),
            }
        }

        /// Open the program, or bring it to the front.
        fn railshot(&self) {
            if own::only_one().is_none() {
                return to_front("Railshot");
            }
            let Some(engine) = self.engine.as_ref().filter(|e| e.is_file()) else {
                return;
            };
            // The one that puts in updates first, where there is one.
            let start = engine.with_file_name("railshot-start.exe");
            let mut c = if start.is_file() {
                Command::new(start)
            } else {
                Command::new(engine)
            };
            if c.get_program() == engine.as_os_str() {
                c.arg("--program");
                if let Some(e) = self.engines.first() {
                    c.arg("--root").arg(&e.root);
                }
            }
            if let Err(e) = own::quiet(&mut c)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                eprintln!("{e}");
            }
        }
    }

    impl ApplicationHandler<Wake> for Hub {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.tray.is_none() {
                let scale = el.primary_monitor().map_or(1.0, |m| m.scale_factor());
                self.tray = self
                    .icon(scale)
                    .map_err(|e| eprintln!("no tray icon: {e}"))
                    .ok();
                if std::env::args().any(|a| a == "--show") {
                    self.open(el, None);
                }
            }
        }

        fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
            match wake {
                Wake::Engines(all) => {
                    self.engines = all;
                    let waiting = self
                        .engines
                        .iter()
                        .filter(|e| e.background && e.waiting.is_some())
                        .count();
                    let running = self.engines.iter().filter(|e| e.background).count() - waiting;
                    if let Some(t) = &self.tray {
                        let _ = t.set_tooltip(Some(format!(
                            "Railshot: {}. Click to look",
                            count(running, waiting)
                        )));
                    }
                    self.tell();
                }
                Wake::Load(l) => {
                    self.load = l;
                    self.tell();
                }
                Wake::Press(at) => {
                    // Pressing the icon while the window is open has just closed it.
                    let just = self
                        .closed
                        .take()
                        .is_some_and(|c| c.elapsed() < Duration::from_millis(400));
                    if self.open.is_some() {
                        self.close();
                    } else if !just {
                        self.open(el, Some(at));
                    }
                }
                Wake::Paint(delay) => {
                    let at = Instant::now() + delay;
                    self.next = Some(self.next.map_or(at, |n| n.min(at)));
                }
                Wake::Gone => el.exit(),
            }
        }

        fn about_to_wait(&mut self, el: &ActiveEventLoop) {
            if self.next.is_some_and(|n| n <= Instant::now()) {
                self.next = None;
                if let Some((s, _)) = &self.open {
                    s.window.request_redraw();
                }
            }
            el.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            let Some((s, _)) = &mut self.open else { return };
            s.hear(&event);
            match event {
                WindowEvent::CloseRequested => self.close(),
                WindowEvent::Focused(false) => {
                    self.closed = Some(Instant::now());
                    self.close();
                }
                WindowEvent::RedrawRequested => self.draw(),
                _ => {}
            }
        }
    }
}

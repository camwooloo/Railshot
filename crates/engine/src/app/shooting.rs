//! The tactical shooter in the window: it gets the keys, the mouse and the picture, and everything else waits until it is closed.

use super::*;
use std::path::PathBuf;
use crate::editor::shooter::Ask;
use crate::shooter::pack::Work;
use crate::shooter::{Start, Then};

/// What AI tools can ask of it, besides a screenshot.
const COMMANDS: [&str; 4] = ["open_shooter", "play_shooter", "shooter", "close_shooter"];

impl Engine {
    pub(super) fn open_shooter(&mut self, start: &Start) -> Result<(), String> {
        if self.bench.is_some() || self.queue.is_some() {
            return Err("a benchmark is running".into());
        }
        self.close_shooter();
        if self.play.is_some() {
            self.stop_play();
        }
        self.need_card()?;
        let own = self.shooter_folder();
        let r = self.renderer.as_mut().ok_or("the graphics card is not ready")?;
        let mut start = start.clone();
        let mut notes = vec![];
        if start.folder.as_os_str().is_empty() {
            start.ours = true;
            let work = self.shooter_pack.take();
            if let Some(w) = work.or_else(|| shooter::pack::ready(&own).is_none().then(|| Work::start(&own, &|m, size| r.material_picture(m, size)))) {
                w.end()?;
            }
            start.folder = shooter::pack::ready(&own).ok_or("our own weapons are not there")?;
            shooter::pack::lend_skins(&start.folder, &self.doc.root, &|m, size| r.material_picture(m, size))?;
        }
        let range = start.ours && start.map == "Skins";
        if range || start.map == shooter::SCENE || start.ours && start.map.is_empty() {
            let began = Instant::now();
            let painter = |m, size| r.material_picture(m, size);
            let (made, name) = if range {
                let (scene, library) = shooter::range::scene(&self.doc)?;
                start.map = shooter::SCENE.into();
                (shooter::own::level(&scene, &library, &painter)?, shooter::range::NAME)
            } else {
                (shooter::own::level(&self.doc.scene, &self.doc.library, &painter)?, &*self.doc.file)
            };
            start.scene = own.join("shooter").join(format!("{name}.map"));
            let cant = |e| format!("the place could not be written: {e}");
            valengine::files::save(&start.scene, &made.map).map_err(cant)?;
            valengine::files::save(&start.scene.with_extension("air"), &made.air.unwrap_or_default()).map_err(cant)?;
            valengine::files::save(&start.scene.with_extension("names"), made.names.as_bytes()).map_err(cant)?;
            valengine::files::save(&start.scene.with_extension("sites"), made.sites.as_bytes()).map_err(cant)?;
            println!("The map for the shooter took {:.1} s", began.elapsed().as_secs_f32());
            notes = made.notes;
        }
        r.lend(Some(false))?;
        let size = r.window_size();
        let window = (!self.hidden).then(|| self.window.clone());
        match Shooter::new(r, size, &start, &own, window, self.mute) {
            Ok(mut s) => {
                self.editor.shooter.said = None;
                s.set_focus(self.focused || self.hidden);
                s.notes = notes;
                self.shooter = Some(Box::new(s));
                self.editor.studio.silence();
                self.keys.clear();
                self.after_switch();
                Ok(())
            }
            Err(e) => {
                r.lend(None)?;
                Err(e)
            }
        }
    }

    /// Where the shooter keeps what it makes.
    fn shooter_folder(&self) -> PathBuf {
        self.store.folder().map_or_else(|| self.doc.root.join(".railshot/player"), Into::into)
    }

    /// The first time, our own weapons and bots are made, which takes a while. The window goes on meanwhile. True while there is something to wait for.
    fn shooter_waits(&mut self, now: Instant) -> bool {
        let Some(start) = &self.shooter_soon else { return false };
        if !start.folder.as_os_str().is_empty() || self.hidden || self.shooter_only {
            return false;
        }
        if self.shooter_pack.is_none() {
            let own = self.shooter_folder();
            let Some(r) = self.renderer.as_ref().filter(|_| shooter::pack::ready(&own).is_none()) else { return false };
            self.shooter_pack = Some(Work::start(&own, &|m, size| r.material_picture(m, size)));
        }
        let Some(w) = self.shooter_pack.as_ref().filter(|w| !w.is_finished()) else { return false };
        let (done, all) = w.so_far();
        self.editor.shooter.said = Some(Ok(format!("Making our weapons and bots, only this first time: {done} of {all}")));
        self.paint_at = now;
        true
    }

    /// What the page Shooter asks for.
    pub(super) fn shooter_wish(&mut self, a: Ask) {
        self.editor.shooter.said = None;
        match a {
            Ask::Scene(with) => self.shooter_soon = Some(with.start(shooter::SCENE)),
            Ask::Range(with) => self.shooter_soon = Some(with.start("Skins")),
            Ask::Terracotta(with) => {
                let here = self.doc.file.starts_with("terracotta");
                if !here && self.doc.unsaved() {
                    self.editor.shooter.said = Some(Err("the open scene has changes. Save it first, then open the map".into()));
                } else if let Err(e) = if here { Ok(()) } else { self.doc.start_game("terracotta", None, None, None).map(|s| self.look_from(s)) } {
                    self.editor.shooter.said = Some(Err(e));
                } else {
                    self.shooter_soon = Some(with.start(shooter::SCENE));
                }
            }
        }
        self.paint_at = Instant::now();
    }

    pub(super) fn close_shooter(&mut self) {
        let Some(mut s) = self.shooter.take() else { return };
        s.close();
        self.capture(false);
        self.window.set_cursor(winit::window::CursorIcon::Default);
        if let Some(Err(e)) = self.renderer.as_mut().map(|r| r.lend(None)) {
            eprintln!("{e}");
        }
        self.paint_at = Instant::now();
        self.after_switch();
    }

    /// True if it was for the shooter.
    pub(super) fn shooter_event(&mut self, el: &ActiveEventLoop, event: &WindowEvent) -> bool {
        let scale = self.window.scale_factor() as f32;
        let Some(s) = &mut self.shooter else { return false };
        match event {
            WindowEvent::CloseRequested if self.background => return false,
            WindowEvent::CloseRequested => {
                self.close_shooter();
                self.keep_unsaved();
                el.exit();
            }
            WindowEvent::Resized(size) => {
                s.resize(size.width, size.height);
                return false;
            }
            WindowEvent::KeyboardInput { event: k, .. } if k.physical_key == PhysicalKey::Code(KeyCode::F11) => {
                if k.state == ElementState::Pressed && !k.repeat {
                    let full = self.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                    self.window.set_fullscreen(full);
                }
            }
            e => {
                if let WindowEvent::Focused(on) = e {
                    self.focused = *on;
                }
                s.event(e, scale);
            }
        }
        true
    }

    /// True if the shooter has the window, and nothing else has to be drawn.
    pub(super) fn shooter_frame(&mut self, now: Instant) -> Result<bool, String> {
        if self.renderer.is_some()
            && !self.shooter_waits(now)
            && let Some(start) = self.shooter_soon.take()
            && let Err(e) = self.open_shooter(&start)
        {
            if self.shooter_only {
                return Err(e);
            }
            self.editor.shooter.said = Some(Err(e));
            self.paint_at = now;
        }
        let Some(s) = &mut self.shooter else { return Ok(false) };
        let real = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        if self.hidden {
            return Ok(true);
        }
        let cursor = s.cursor();
        if let Some(c) = cursor {
            self.window.set_cursor(c);
        }
        let vsync = s.vsync();
        self.capture(cursor.is_none() && self.focused);
        let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else { return Ok(true) };
        r.lend(Some(vsync))?;
        let drawn = r.with_window(|window| s.frame(window))?;
        let waited = r.waited;
        self.last_drawn = now;
        if !drawn {
            // Minimised or covered. Don't spin.
            std::thread::sleep(Duration::from_millis(5));
        }
        match s.then() {
            Then::GoOn => {}
            Then::Move => s.move_on(r, r.window_size()),
            Then::Leave => {
                self.close_shooter();
                self.quit = self.shooter_only;
            }
        }
        self.show_window();
        self.perf.add(real, (now.elapsed().as_secs_f32() - waited).max(0.0));
        Ok(true)
    }

    /// None: the command is for somebody else.
    pub(super) fn answer_shooter(&mut self, command: &str, args: &Value) -> Option<Result<Value, String>> {
        if !COMMANDS.contains(&command) {
            self.shooter.as_ref()?;
            return match command {
                "screenshot" => Some(self.shooter_picture(args)),
                "stop" => {
                    self.close_shooter();
                    Some(Ok(self.status()))
                }
                "play" | "benchmark" | "walk" | "performance" | "preview_effect" => Some(Err("the shooter is open. Use close_shooter first".into())),
                _ => None,
            };
        }
        Some(self.ask_shooter(command, args))
    }

    fn ask_shooter(&mut self, command: &str, args: &Value) -> Result<Value, String> {
        const CLOSED: &str = "the shooter is not open. Use open_shooter first";
        match command {
            "open_shooter" => {
                let text = |k: &str| args[k].as_str().unwrap_or("").to_string();
                let (folder, map) = (text("folder"), text("map"));
                // What the scene says about its game counts where nothing else is asked for.
                let mut rules = self.doc.scene.shooter.as_deref().cloned().unwrap_or_else(|| shooter::Rules { mode: shooter::Mode::Free, bots: 0, ..Default::default() });
                let range = map == "Skins" || !folder.is_empty();
                if range {
                    (rules.mode, rules.bots) = (shooter::Mode::Free, 0);
                }
                if let Some(m) = args["mode"].as_str() {
                    rules.mode = shooter::Mode::called(m)?;
                } else if let Some(on) = args["deathmatch"].as_bool() {
                    rules.mode = if on { shooter::Mode::Deathmatch } else { shooter::Mode::Free };
                }
                let number = |k: &str, now: u32| args[k].as_u64().map_or(now, |n| n as u32);
                (rules.rounds, rules.kills, rules.bots) = (number("rounds", rules.rounds), number("kills", rules.kills), number("bots", rules.bots));
                if let Some(s) = args["side"].as_str() {
                    rules.side = shooter::First::called(s)?;
                }
                if let Some(r) = args["bots_rank"].as_str() {
                    rules.rank = r.into();
                }
                rules.check()?;
                let mut start = Start { folder: folder.into(), ours: false, ..rules.start(&map) };
                if let Some(s) = args["skin"].as_str() {
                    start.skin = Some(s.into());
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.open_shooter(&start)?;
                self.end_turn(turn, began);
                let s = self.shooter.as_ref().ok_or(CLOSED)?;
                let mut v = s.report();
                merge(&mut v, json!({ "maps": s.maps() }));
                Ok(v)
            }
            "play_shooter" => {
                if !self.hidden {
                    return Err("the window is open and belongs to the person. This only plays without a window".into());
                }
                let turn = self.need_turn()?;
                let began = Instant::now();
                self.need_card()?;
                let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else { return Err(CLOSED.into()) };
                let done = s.play(args, |s| r.with_window(|w| s.frame(w)).map(|_| ()));
                self.last_drawn = Instant::now();
                self.end_turn(turn, began);
                done
            }
            "shooter" => Ok(self.shooter.as_ref().ok_or(CLOSED)?.report()),
            _ => {
                self.close_shooter();
                Ok(json!({ "closed": true }))
            }
        }
    }

    fn shooter_picture(&mut self, args: &Value) -> Result<Value, String> {
        let turn = self.need_turn()?;
        let began = Instant::now();
        let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else { return Err("the graphics card is not ready".into()) };
        let image = r.picture_of(|window| s.frame(window));
        self.end_turn(turn, began);
        answer_picture(&self.doc.root, image, args)
    }
}

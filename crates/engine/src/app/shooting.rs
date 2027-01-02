//! The tactical shooter in the window: it gets the keys, the mouse and the picture, and everything else waits until it is closed.

use super::*;
use crate::editor::shooter::Ask;
use crate::shooter::pack::Work;
use crate::shooter::{Start, Then};
use std::path::PathBuf;

/// What AI tools can ask of it, besides a screenshot.
const COMMANDS: [&str; 4] = ["open_shooter", "play_shooter", "shooter", "close_shooter"];

impl Engine {
    pub(super) fn open_shooter(&mut self, start: &Start) -> Result<(), String> {
        if self.bench.is_some() || self.queue.is_some() {
            return Err("a benchmark is running".into());
        }
        if !start.folder.as_os_str().is_empty() {
            shooter::keep_folder(&start.folder)?;
        }
        self.close_shooter();
        if self.play.is_some() {
            self.stop_play();
        }
        self.need_card()?;
        let own = self.shooter_folder();
        let r = self
            .renderer
            .as_mut()
            .ok_or("the graphics card is not ready")?;
        let mut start = start.clone();
        let mut notes = vec![];
        // Our own weapons, for everybody without ValEngine's folder.
        if start.folder.as_os_str().is_empty() && (start.ours || shooter::known_folder().is_none())
        {
            start.ours = true;
            let work = self.shooter_pack.take();
            if let Some(w) = work.or_else(|| {
                shooter::pack::ready(&own)
                    .is_none()
                    .then(|| Work::start(&own, &|m, size| r.material_picture(m, size)))
            }) {
                w.end()?;
            }
            start.folder = shooter::pack::ready(&own).ok_or("our own weapons are not there")?;
        }
        if start.map == shooter::SCENE {
            let (map, said) =
                shooter::own::level(&self.doc.scene, &self.doc.library, &|m, size| {
                    r.material_picture(m, size)
                })?;
            start.scene = own.join("shooter").join(format!("{}.map", self.doc.file));
            valengine::files::save(&start.scene, &map)
                .map_err(|e| format!("the place could not be written: {e}"))?;
            notes = said;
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
        self.store
            .folder()
            .map_or_else(|| self.doc.root.join(".railshot/player"), Into::into)
    }

    /// The first time, our own weapons and bots are made, which takes a while. The window goes on meanwhile. True while there is something to wait for.
    fn shooter_waits(&mut self, now: Instant) -> bool {
        let Some(start) = &self.shooter_soon else {
            return false;
        };
        let ours = start.folder.as_os_str().is_empty()
            && (start.ours || shooter::known_folder().is_none());
        if !ours || self.hidden || self.shooter_only {
            return false;
        }
        if self.shooter_pack.is_none() {
            let own = self.shooter_folder();
            let Some(r) = self
                .renderer
                .as_ref()
                .filter(|_| shooter::pack::ready(&own).is_none())
            else {
                return false;
            };
            self.shooter_pack = Some(Work::start(&own, &|m, size| r.material_picture(m, size)));
        }
        let Some(w) = self.shooter_pack.as_ref().filter(|w| !w.is_finished()) else {
            return false;
        };
        let (done, all) = w.so_far();
        self.editor.shooter.said = Some(Ok(format!(
            "Making our weapons and bots, only this first time: {done} of {all}"
        )));
        self.paint_at = now;
        true
    }

    /// What the page Shooter asks for.
    pub(super) fn shooter_wish(&mut self, a: Ask) {
        self.editor.shooter.said = None;
        match a {
            Ask::Folder => {
                if let Some(f) = choose(&self.window, true) {
                    self.editor.shooter.said = Some(
                        shooter::keep_folder(&f)
                            .map(|_| "Ready. Open the main menu, or a map.".into()),
                    );
                    self.editor.shooter.forget();
                }
            }
            Ask::Ours(bots) => {
                self.shooter_soon = Some(Start {
                    map: shooter::SCENE.into(),
                    ours: true,
                    bots,
                    ..Start::default()
                })
            }
            Ask::Terracotta(bots) => {
                let here = self.doc.file.starts_with("terracotta");
                if !here && self.doc.unsaved() {
                    self.editor.shooter.said = Some(Err(
                        "the open scene has changes. Save it first, then open the map".into(),
                    ));
                } else if let Err(e) = if here {
                    Ok(())
                } else {
                    self.doc
                        .start_game("terracotta", None, None, None)
                        .map(|s| self.look_from(s))
                } {
                    self.editor.shooter.said = Some(Err(e));
                } else {
                    self.shooter_soon = Some(Start {
                        map: shooter::SCENE.into(),
                        ours: true,
                        bots,
                        ..Start::default()
                    });
                }
            }
            Ask::Open(map) => {
                self.shooter_soon = Some(Start {
                    map,
                    ..Start::default()
                })
            }
        }
        self.paint_at = Instant::now();
    }

    pub(super) fn close_shooter(&mut self) {
        let Some(mut s) = self.shooter.take() else {
            return;
        };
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
        let Some(s) = &mut self.shooter else {
            return false;
        };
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
            WindowEvent::KeyboardInput { event: k, .. }
                if k.physical_key == PhysicalKey::Code(KeyCode::F11) =>
            {
                if k.state == ElementState::Pressed && !k.repeat {
                    let full = self
                        .window
                        .fullscreen()
                        .is_none()
                        .then_some(Fullscreen::Borderless(None));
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
        let Some(s) = &mut self.shooter else {
            return Ok(false);
        };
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
        let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else {
            return Ok(true);
        };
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
        self.perf
            .add(real, (now.elapsed().as_secs_f32() - waited).max(0.0));
        Ok(true)
    }

    /// None: the command is for somebody else.
    pub(super) fn answer_shooter(
        &mut self,
        command: &str,
        args: &Value,
    ) -> Option<Result<Value, String>> {
        if !COMMANDS.contains(&command) {
            self.shooter.as_ref()?;
            return match command {
                "screenshot" => Some(self.shooter_picture(args)),
                "stop" => {
                    self.close_shooter();
                    Some(Ok(self.status()))
                }
                "play" | "benchmark" | "walk" | "performance" | "preview_effect" => {
                    Some(Err("the shooter is open. Use close_shooter first".into()))
                }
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
                let drill = args["drill"]
                    .as_str()
                    .map(|d| d.trim_end_matches(".drill").to_string());
                let mut start = Start {
                    folder: text("folder").into(),
                    map: text("map"),
                    ours: args["own_weapons"].as_bool().unwrap_or(false),
                    ..Start::default()
                };
                if let Some(d) = drill {
                    let data = if start.folder.as_os_str().is_empty() {
                        shooter::known_folder().ok_or("choose the folder of ValEngine first")?
                    } else {
                        start.folder.clone()
                    };
                    start.drill = Some(shooter::drill_in(&data, &start.map, &d)?);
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
                let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else {
                    return Err(CLOSED.into());
                };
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
        let (Some(s), Some(r)) = (&mut self.shooter, &mut self.renderer) else {
            return Err("the graphics card is not ready".into());
        };
        let image = r.picture_of(|window| s.frame(window));
        self.end_turn(turn, began);
        answer_picture(&self.doc.root, image, args)
    }
}

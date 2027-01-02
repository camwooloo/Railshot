//! Brings the menus of a running game together with the window, the mouse, the keys and the sound.

use super::*;
use crate::menu::{Nav, chart};
use crate::menu::run::{Hand, Wish};
use crate::menu::values::Values;
use winit::event::KeyEvent;

/// While something on a display moves by itself.
const SMOOTH: Duration = Duration::from_millis(16);
/// While the mouse is in a menu.
const QUICK: Duration = Duration::from_millis(8);
/// How long a direction is held before it goes on, and how long until the next time.
const FIRST: Duration = Duration::from_millis(380);
const THEN: Duration = Duration::from_millis(110);

impl Engine {
    pub(super) fn has_menu(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.game().world.menus.has_menu())
    }

    /// How long the interface of a running game may stay as it is.
    pub(super) fn rest_of_interface(&self) -> Duration {
        let Some(p) = &self.play else { return HUD_EVERY };
        let m = &p.game().world.menus;
        // With the mouse free there are buttons at the top, which have to follow it.
        if m.has_menu() && !self.hidden { QUICK } else if m.restless() || self.face.is_none() && !self.captured && self.pointer.y < 0.12 { SMOOTH } else { HUD_EVERY }
    }

    /// The marks on maps go along with what they stand for, and the land under them is painted once.
    pub(super) fn mind_maps(&mut self) {
        let Some(p) = &self.play else { return };
        if !p.game().world.menus.follows() {
            return;
        }
        let charts = p.game().world.menus.charts();
        if charts.is_empty() {
            return;
        }
        let (view, size) = (p.view(), self.window.inner_size());
        let g = &mut *p.game_mut();
        let w = &mut g.world;
        if let (Some(l), area) = (&w.scene.land, charts[0].1)
            && !self.charted.as_ref().is_some_and(|(a, old)| *a == area && old.same_ground(l))
        {
            crate::menu::paint::give(&self.ctx, chart::LAND, chart::paint(&w.scene, l, area));
            self.charted = Some((area, l.clone()));
            w.menus.dirty = true;
        } else if w.scene.land.is_none() && self.charted.take().is_some() {
            crate::menu::paint::take_back(&self.ctx, chart::LAND);
        }
        let feet = g.player.exists().then(|| (g.player.feet(), g.player.yaw.to_degrees()));
        let ground = feet.map_or(0.0, |f| f.0.y);
        let (tall, aspect) = ((view.fov * 0.5).tan(), size.width.max(1) as f32 / size.height.max(1) as f32);
        let corner = |x: f32, y: f32| {
            let way = view.rot * Vec3::new(x * tall * aspect, y * tall, -1.0);
            let at = view.eye + way * ((view.eye.y - ground).max(0.0) / (-way.y).max(0.05));
            Vec2::new(at.x, at.z)
        };
        let corners = [corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0)];
        let mut menus = std::mem::take(&mut w.menus);
        menus.follow(&charts, &chart::Now { find: &|id| w.where_is(id), player: feet, view: corners });
        w.menus = menus;
    }

    /// Move through menus with keys or a gamepad. True if a menu has used it, and the game should not hear about it.
    pub(super) fn navigate(&mut self, nav: Nav) -> bool {
        if self.bench.is_some() {
            return false;
        }
        let used = self.play.as_ref().is_some_and(|p| p.game_mut().world.menus.navigate(nav));
        if used {
            self.last_hud = None;
        }
        used
    }

    /// A key while a game runs. True if a menu has used it.
    pub(super) fn menu_key(&mut self, key: KeyCode, event: &KeyEvent) -> bool {
        if self.play.is_none() {
            return false;
        }
        if self.new_button(&key_name(key), event.state == ElementState::Pressed) {
            return true;
        }
        if event.state != ElementState::Pressed {
            return false;
        }
        let writing = self.play.as_ref().is_some_and(|p| p.game().world.menus.is_writing());
        if !self.has_menu() {
            return key == KeyCode::Escape && !event.repeat && self.navigate(Nav::Pause);
        }
        if matches!(key, KeyCode::F1 | KeyCode::F11) {
            return false;
        }
        self.last_hud = None;
        let nav = match key {
            KeyCode::Escape => Nav::Back,
            // A text field takes the rest by itself.
            _ if writing => return true,
            KeyCode::ArrowUp | KeyCode::KeyW => Nav::Up,
            KeyCode::ArrowDown | KeyCode::KeyS => Nav::Down,
            KeyCode::ArrowLeft | KeyCode::KeyA => Nav::Left,
            KeyCode::ArrowRight | KeyCode::KeyD => Nav::Right,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => Nav::Accept,
            KeyCode::Tab if self.shift() => Nav::Previous,
            KeyCode::Tab => Nav::Next,
            _ => return true,
        };
        if let Some(p) = &self.play {
            p.game_mut().world.input.with_pad = false;
        }
        if !event.repeat || !matches!(nav, Nav::Accept | Nav::Back) {
            self.navigate(nav);
        }
        true
    }

    /// A key, button or click while an action waits for its new one. True if it has used it.
    pub(super) fn new_button(&mut self, name: &str, down: bool) -> bool {
        let Some(p) = &self.play else { return false };
        let mut g = p.game_mut();
        if g.world.menus.catching.is_none() {
            return false;
        }
        if down {
            let input = &mut g.world.input;
            input.press(name, true);
            input.press(name, false);
            input.end_step();
            input.take_jump();
            if input.catching().is_none() {
                g.world.menus.catching = None;
            }
        }
        drop(g);
        self.know_keys();
        self.last_hud = None;
        true
    }

    /// The gamepad moves through an open menu. What is left is for the game.
    pub(super) fn pad_in_menus(&mut self, presses: &[(&'static str, bool)]) -> Vec<(&'static str, bool)> {
        if self.play.is_none() || !self.focused || self.bench.is_some() {
            return vec![];
        }
        let mut left = vec![];
        for (name, down) in presses {
            if self.new_button(name, *down) {
                continue;
            }
            if !self.has_menu() {
                if *down && *name == "pad_start" && self.by_pad(Nav::Pause) {
                    continue;
                }
                left.push((*name, *down));
                continue;
            }
            let nav = match *name {
                "pad_a" => Nav::Accept,
                "pad_b" | "pad_start" => Nav::Back,
                "pad_lb" => Nav::Previous,
                "pad_rb" => Nav::Next,
                _ => continue,
            };
            if *down {
                self.by_pad(nav);
            }
        }
        if !self.has_menu() {
            // The button that closed the menu does nothing in the game until it is let go.
            self.pad_again = None;
            self.pad_deaf.retain(|b| self.held.buttons.contains(b));
            self.held.buttons.retain(|b| !self.pad_deaf.contains(b));
            left.retain(|(b, _)| !self.pad_deaf.contains(b));
            return left;
        }
        // A direction that is held down goes on after a moment.
        let on = |b: &str| self.held.buttons.contains(b);
        let s = self.held.sticks[0];
        let (side, level) = (s.x.abs() > 0.6 && s.x.abs() > s.y.abs(), s.y.abs() > 0.6 && s.y.abs() >= s.x.abs());
        let now = [(Nav::Up, on("pad_up") || level && s.y > 0.0), (Nav::Down, on("pad_down") || level && s.y < 0.0), (Nav::Left, on("pad_left") || side && s.x < 0.0), (Nav::Right, on("pad_right") || side && s.x > 0.0)];
        let time = Instant::now();
        match (now.into_iter().find(|n| n.1).map(|n| n.0), self.pad_again) {
            (Some(n), Some((was, _))) if n != was => {
                self.by_pad(n);
                self.pad_again = Some((n, time + FIRST));
            }
            (Some(n), None) => {
                self.by_pad(n);
                self.pad_again = Some((n, time + FIRST));
            }
            (Some(n), Some((_, due))) if time >= due => {
                self.by_pad(n);
                self.pad_again = Some((n, time + THEN));
            }
            (None, _) => self.pad_again = None,
            _ => {}
        }
        self.pad_deaf = self.held.buttons.clone();
        self.held.buttons.clear();
        self.held.sticks = Default::default();
        self.held.triggers = Default::default();
        vec![]
    }
    fn by_pad(&mut self, nav: Nav) -> bool {
        if let Some(p) = &self.play {
            p.game_mut().world.input.with_pad = true;
        }
        self.navigate(nav)
    }

    /// Everything that menus have asked for since the last frame, and the mouse for them.
    pub(super) fn mind_menus(&mut self, el: &ActiveEventLoop) {
        let Some(p) = &self.play else { return };
        let (menu, wishes) = {
            let mut g = p.game_mut();
            let w = &mut g.world;
            for name in w.menus.sounds.drain(..) {
                let volume = if name == "hover" { 0.25 } else { 0.5 };
                w.sounds.push(Sound { name, volume, pitch: 1.0, at: None, how: How::Once });
            }
            (w.menus.has_menu(), std::mem::take(&mut w.menus.wishes))
        };
        if menu != self.in_menu {
            self.in_menu = menu;
            self.last_hud = None;
            if menu {
                self.keys.clear();
                if let Some(p) = &self.play {
                    p.game_mut().world.input.let_go();
                }
                self.know_settings();
                self.capture(false);
            } else {
                // Nothing waits for a new key any more.
                if let Some(p) = &self.play {
                    let mut g = p.game_mut();
                    g.world.menus.catching = None;
                    g.world.input.stop_catching();
                }
                if !self.hidden && self.focused && self.bench.is_none() {
                    self.capture(self.takes_mouse());
                }
            }
        }
        for w in wishes {
            self.grant(w, el);
        }
        self.know_keys();
    }

    fn grant(&mut self, w: Wish, el: &ActiveEventLoop) {
        let Some(p) = &self.play else { return };
        match w {
            Wish::Quit => self.leave_game(el),
            Wish::Restart => self.restart_game(),
            Wish::Scene(name) => p.game_mut().world.next_scene = Some((name, Way::default())),
            Wish::Setting(name, value) => self.use_setting(&name, &value),
            Wish::ResetSettings => {
                self.store.settings().keys().for_each(|k| self.store.set_setting(k, Value::Null));
                self.know_settings();
                self.last_hud = None;
            }
            Wish::Bind(action) => {
                let mut g = p.game_mut();
                let pad = g.world.input.with_pad;
                if let Err(e) = g.world.input.catch(&action, pad) {
                    g.world.menus.catching = None;
                    drop(g);
                    self.complain(&e);
                }
            }
            Wish::ResetKeys => self.store.reset_controls(),
            Wish::Save(slot) => {
                let label = crate::editor::widgets::spoken(&self.doc.file);
                if let Err(e) = self.save_game(&slot, &label) {
                    self.complain(&e);
                }
            }
            Wish::Load(slot) => {
                if let Err(e) = self.load_game(&slot) {
                    self.complain(&e);
                }
            }
        }
    }

    /// The player is done with this game.
    fn leave_game(&mut self, el: &ActiveEventLoop) {
        if self.face.is_some() {
            return el.exit();
        }
        self.stop_play();
    }

    /// From the start, without the title screen. Players begin with the first scene, whichever they have reached.
    pub(super) fn restart_game(&mut self) {
        if let Some(start) = self.face.as_ref().map(|f| f.game.project.start.clone())
            && let Err(e) = self.doc.load(&start)
        {
            return self.complain(&e);
        }
        self.start_play(&crate::save::Way::default());
        if let Some(p) = &self.play {
            p.game_mut().world.menus.close();
        }
    }

    /// The menus show what the settings, keys and saved games are right now.
    pub(super) fn know_settings(&mut self) {
        let t = self.store.taste();
        let mut all: Values = [
            ("volume", json!(t.volume)),
            ("music_volume", json!(t.music_volume)),
            ("mouse_speed", json!(t.mouse_speed)),
            ("stick_speed", json!(t.stick_speed)),
            ("rumble", json!(t.rumble)),
            ("invert_look", json!(t.invert_look)),
            ("full_screen", json!(self.window.fullscreen().is_some())),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        // What a game has made up itself.
        for (k, v) in self.store.settings() {
            all.entry(k).or_insert(v);
        }
        if let Some(r) = &self.renderer {
            all.insert("quality".into(), json!(r.options.quality));
            all.insert("upscale".into(), json!(r.options.upscale));
        }
        if let Some(p) = &self.play {
            p.game_mut().world.menus.settings = all;
        }
        self.keys_known.0 = u64::MAX;
        self.know_keys();
        self.know_saves();
    }

    /// Words for the keys, or for the buttons of the gamepad while that is in use.
    fn know_keys(&mut self) {
        let Some(p) = &self.play else { return };
        let g = &mut *p.game_mut();
        let w = &mut g.world;
        let now = (self.store.revision(), w.input.with_pad, w.input.maker);
        if w.menus.is_empty() || now == self.keys_known {
            return;
        }
        self.keys_known = now;
        let controls = self.store.controls();
        w.menus.keys = controls.actions.iter().map(|a| (a.name.clone(), w.input.words(&a.name))).collect();
        w.menus.keys.insert("pause".into(), if now.1 { crate::controls::button_words("pad_start", now.2) } else { "Esc".into() });
        // Those that turn the view belong to the stick and the mouse.
        let list: Vec<Value> = controls.actions.iter().filter(|a| !a.name.starts_with("look_")).map(|a| json!({ "name": a.name, "label": a.label })).collect();
        w.menus.set("actions", json!(list));
        w.menus.dirty = true;
        self.last_hud = None;
    }

    pub(super) fn know_saves(&mut self) {
        let Some(p) = &self.play else { return };
        let mut g = p.game_mut();
        if !g.world.menus.is_empty() {
            let list: Vec<Value> = self.store.list().iter().filter(|s| !s.broken).map(|s| json!(s)).collect();
            g.world.menus.set("saved_games", json!(list));
        }
    }

    /// What a player has chosen the last time, before the renderer is made. Only in a game of its own: in the program
    /// the quality belongs to whoever makes the game.
    pub(super) fn recall_settings(&mut self) {
        let kept = self.store.settings();
        let text = |name: &str| kept.get(name).and_then(Value::as_str).unwrap_or("");
        self.options.quality = Quality::parse(text("quality")).unwrap_or(self.options.quality);
        self.options.upscale = Upscale::parse(text("upscale")).unwrap_or(self.options.upscale);
        if let Some(full) = kept.get("full_screen").and_then(Value::as_bool)
            && full != self.window.fullscreen().is_some()
        {
            self.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn use_setting(&mut self, name: &str, value: &Value) {
        let text = value.as_str().unwrap_or("");
        match name {
            "quality" => drop(Quality::parse(text).zip(self.renderer.as_mut()).map(|(q, r)| r.set_quality(q))),
            "upscale" => drop(Upscale::parse(text).zip(self.renderer.as_mut()).map(|(u, r)| r.set_upscale(u))),
            "full_screen" if !self.hidden => {
                let full = (value == &json!(true)).then_some(Fullscreen::Borderless(None));
                if self.window.fullscreen().is_some() != full.is_some() {
                    self.window.set_fullscreen(full);
                }
            }
            _ => {}
        }
        self.store.set_setting(name, value.clone());
        self.last_hud = None;
    }
}

/// What the mouse and keyboard have done since the last picture. `elsewhere` means that the mouse is on something in front.
pub(super) fn hand(ctx: &egui::Context, elsewhere: bool) -> Hand {
    ctx.input(|i| {
        let mut h = Hand {
            at: if elsewhere { None } else { i.pointer.latest_pos() },
            moved: i.pointer.delta() != egui::Vec2::ZERO,
            down: i.pointer.primary_down(),
            pressed: i.pointer.primary_pressed(),
            released: i.pointer.primary_released(),
            wheel: i.smooth_scroll_delta().y * 1.6,
            ..Default::default()
        };
        for e in &i.events {
            match e {
                egui::Event::Text(t) | egui::Event::Paste(t) => h.text.push_str(t),
                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => h.erase += 1,
                egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => h.done = true,
                _ => {}
            }
        }
        h
    })
}

//! Brings the menus of a running game together with the window, the mouse, the keys and the sound.

use super::*;
use crate::menu::Nav;
use crate::menu::run::{Hand, Wish};
use crate::menu::values::Values;
use winit::event::KeyEvent;

/// While something on a display moves by itself.
const SMOOTH: Duration = Duration::from_millis(16);
/// While the mouse is in a menu.
const QUICK: Duration = Duration::from_millis(8);

impl Engine {
    pub(super) fn has_menu(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.game().world.menus.has_menu())
    }

    /// How long the interface of a running game may stay as it is.
    pub(super) fn rest_of_interface(&self) -> Duration {
        let Some(p) = &self.play else { return HUD_EVERY };
        let m = &p.game().world.menus;
        // With the mouse free there are buttons at the top, which have to follow it.
        if m.has_menu() && !self.hidden { QUICK } else if m.restless() || !self.captured && self.pointer.y < 0.12 { SMOOTH } else { HUD_EVERY }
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
        if event.state != ElementState::Pressed || self.play.is_none() {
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
        if !event.repeat || !matches!(nav, Nav::Accept | Nav::Back) {
            self.navigate(nav);
        }
        true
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
                    p.game_mut().world.input.down.clear();
                }
                self.know_settings();
                self.capture(false);
            } else if !self.hidden && self.focused && self.bench.is_none() {
                self.capture(self.takes_mouse());
            }
        }
        for w in wishes {
            self.grant(w, el);
        }
    }

    fn grant(&mut self, w: Wish, el: &ActiveEventLoop) {
        let Some(p) = &self.play else { return };
        match w {
            Wish::Quit => self.leave_game(el),
            Wish::Restart => self.restart_game(),
            Wish::Scene(name) => p.game_mut().world.next_scene = Some(name),
            Wish::Setting(name, value) => self.use_setting(&name, &value),
            Wish::ResetSettings => {
                for (name, value) in crate::menu::run::examples().1 {
                    p.game_mut().world.menus.settings.insert(name, value);
                }
                let all = p.game().world.menus.settings.clone();
                all.iter().for_each(|(n, v)| self.use_setting(n, v));
                self.know_settings();
                self.last_hud = None;
            }
            Wish::Bind(_) | Wish::ResetKeys | Wish::Save(_) | Wish::Load(_) => {
                let mut g = p.game_mut();
                g.world.menus.catching = None;
                let time = g.world.time;
                g.log.add(time, "keys and saved games are not there yet".into());
            }
        }
    }

    /// The player is done with this game.
    fn leave_game(&mut self, _el: &ActiveEventLoop) {
        self.stop_play();
    }

    /// From the start of the scene, without its title screen.
    pub(super) fn restart_game(&mut self) {
        let settings = self.play.as_ref().map(|p| p.game().world.menus.settings.clone()).unwrap_or_default();
        self.start_play();
        if let Some(p) = &self.play {
            let m = &mut p.game_mut().world.menus;
            m.settings = settings;
            m.close();
        }
    }

    /// The menus show what the settings are right now.
    pub(super) fn know_settings(&mut self) {
        let mut all: Values = crate::menu::run::examples().1;
        if let Some(r) = &self.renderer {
            all.insert("quality".into(), json!(r.options.quality));
            all.insert("upscale".into(), json!(r.options.upscale));
        }
        all.insert("full_screen".into(), json!(self.window.fullscreen().is_some()));
        if let Some(p) = &self.play {
            let m = &mut p.game_mut().world.menus;
            for (k, v) in all {
                // What only the game knows stays as the player has set it.
                if matches!(k.as_str(), "quality" | "upscale" | "full_screen") || !m.settings.contains_key(&k) {
                    m.settings.insert(k, v);
                }
            }
            m.keys = crate::menu::run::examples().0;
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

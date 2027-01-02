//! The room of the Collection and the skin being looked at in it. One that was already read is shown as its model, which can be turned
//! with the mouse and goes back to its pose as if a magnet held it; until then, there is its picture.
use super::desk::Cursor;
use super::kit::{MenuKit, cream};
use crate::app::{App, KNIFE, is_current, loadout};
use crate::math::{Vec3, vec3};
use crate::render::air_light::OPEN_AIR;
use crate::render::renderer::{Camera, Light, Room};
use crate::ui::game::art::HudSound;
use crate::ui::list::At;
use crate::weapons::skins::skin_file;
use crate::weapons::weapon::{Display, Received, Weapon};
use std::path::PathBuf;

const FOV: f32 = 28.0;
/// How far it turns by itself, in radians.
const SWAY: f32 = 0.34;
const LIFT: f32 = 0.1;
/// Where the pull of the mouse would end, in radians.
const MOST: At = [3.7, 1.5];

/// The further it is, the harder it is to pull.
fn reached(pull: f32, most: f32) -> f32 {
    most * pull / (most + pull.abs())
}
fn pull_for(at: f32, most: f32) -> f32 {
    at / (1.0 - (at.abs() / most).min(0.95))
}

fn spring(at: &mut f32, speed: &mut f32, target: f32, rate: f32, damping: f32, dt: f32) {
    *speed += (rate * rate * (target - *at) - 2.0 * damping * rate * *speed) * dt;
    *at += *speed * dt;
}

/// What the page asks of the room.
#[derive(Clone, Copy, Default)]
struct Asks {
    aside: f32,
    panels: f32,
    platform: f32,
    cover: f32,
}

pub struct Showcase {
    weapon: Weapon,
    view: Display,
    /// What is on display.
    key: String,
    asked: bool,
    ready: bool,
    /// A skin is being looked at.
    on_stage: bool,
    /// How far from its pose, in radians, and how much the mouse has pulled.
    turned: At,
    speed: At,
    pull: At,
    zoom: f32,
    zoom_wanted: f32,
    /// While it is being turned the menu goes away, and it takes the middle of the screen.
    open: f32,
    held: bool,
    since: f64,
    checked: f64,
    /// The color whose wallpaper is seen.
    behind: String,
    behind_wanted: String,
    /// How much of the picture is seen.
    seen: f32,
    cover: f32,
    asks: Asks,
    /// On their way to what is asked.
    panels: f32,
    platform: f32,
}

impl Showcase {
    pub fn new(mut weapon: Weapon) -> Self {
        weapon.silent = true;
        weapon.keeps = 3;
        Self {
            weapon,
            view: Display::default(),
            key: String::new(),
            asked: false,
            ready: false,
            on_stage: false,
            turned: [0.0; 2],
            speed: [0.0; 2],
            pull: [0.0; 2],
            zoom: 1.0,
            zoom_wanted: 1.0,
            open: 0.0,
            held: false,
            since: 0.0,
            checked: 0.0,
            behind: String::new(),
            behind_wanted: String::new(),
            seen: 1.0,
            cover: 1.0,
            asks: Asks::default(),
            panels: 0.0,
            platform: 0.0,
        }
    }

    /// `cover`: how much of the match is hidden.
    pub fn begin_page(&mut self, cover: f32) {
        self.asks = Asks {
            cover,
            ..Default::default()
        };
    }

    /// The room of the Collection. `stage`: with the dark sides and the floor something stands on.
    pub fn ask_room(&mut self, stage: bool) {
        self.asks.cover = 1.0;
        if stage {
            (self.asks.panels, self.asks.platform) = (1.0, 1.0);
        }
    }

    pub fn put_aside(&mut self, by: f32) {
        self.asks.aside = by;
    }

    pub fn forget_wallpaper(&mut self) {
        self.behind_wanted.clear();
    }

    /// Follows the hand with some weight; let go, it is pulled back, passes its pose a little and stops there.
    fn swing(&mut self, dt: f32) {
        const SLICE: f32 = 1.0 / 240.0;
        let target = if self.held {
            [0, 1].map(|k| reached(self.pull[k], MOST[k]))
        } else {
            [0.0; 2]
        };
        let (rate, damping) = if self.held { (20.0, 1.0) } else { (8.5, 0.5) };
        let mut left = dt.min(0.1);
        while left > 0.0 {
            let step = left.min(SLICE);
            for k in 0..2 {
                let (at, speed) = (&mut self.turned[k], &mut self.speed[k]);
                spring(at, speed, target[k], rate, damping, step);
            }
            left -= SLICE;
        }
        let (goes, rate) = if self.held { (1.0, 11.0) } else { (0.0, 6.0) };
        self.open += (goes - self.open) * (1.0 - (-rate * dt as f32).exp());
        if (goes - self.open).abs() < 0.002 {
            self.open = goes;
        }
    }
}

impl App {
    /// The files of something and whether they can be used as they are.
    fn files_of(&mut self, name: &str, color: &str) -> (PathBuf, PathBuf, bool) {
        let file = self.weapon_file(name);
        let skin = self.find_skin(name, color);
        let skin = skin.map(|k| skin_file(&self.options.data, &k));
        let read = is_current(&file, loadout::WEAPON)
            && skin.as_ref().is_none_or(|s| is_current(s, loadout::SKIN));
        (file, skin.unwrap_or_default(), read)
    }

    /// `at` and `size`: the room it has, in the units of the menu.
    pub(super) fn show_skin(
        &mut self,
        kit: &mut MenuKit,
        name: &str,
        color: &str,
        at: At,
        size: At,
    ) {
        let (time, dt) = (self.time, self.dt);
        let key = format!("{name}|{color}");
        let fresh = self.menus.showcase.key != key;
        if fresh || time - self.menus.showcase.checked > 0.5 {
            let (file, skin, read) = self.files_of(name, color);
            let s = &mut self.menus.showcase;
            s.checked = time;
            if fresh {
                s.key = key;
                (s.asked, s.ready) = (false, false);
                (s.turned, s.speed) = ([0.0; 2], [0.0; 2]);
                (s.zoom, s.zoom_wanted) = (1.0, 1.0);
                s.since = time;
            }
            if read && !s.asked {
                s.weapon.ask(name, &file, &skin, 0);
                s.asked = true;
            }
        }
        let s = &mut self.menus.showcase;
        if s.asked && !s.ready {
            let got = s.weapon.receive(&mut self.sound, self.options.waits);
            if got == Received::Swapped {
                s.ready = true;
                s.since = time;
            }
        }

        let was_held = std::mem::take(&mut s.held);
        if s.ready {
            kit.zone_with("showcase", at, size, None, None);
            let over = kit.over();
            if over {
                let by = 1.15f32.powf(kit.desk.wheel);
                s.zoom_wanted = (s.zoom_wanted * by).clamp(0.6, 3.5);
            }
            s.zoom += (s.zoom_wanted - s.zoom) * (1.0 - (-14.0 * dt).exp());
            if kit.desk.is_taken() {
                s.pull = [0, 1].map(|k| pull_for(s.turned[k], MOST[k]));
            }
            s.held = kit.desk.is_held();
            if s.held {
                let (moved, u) = (kit.desk.moved, kit.art.unit());
                s.pull[0] -= moved[0] / u * 0.0085;
                s.pull[1] += moved[1] / u * 0.0065;
            }
            if over || s.held {
                kit.desk.cursor = Cursor::Turn;
            }
        }
        if s.held != was_held {
            // when it is taken and when it is let go, as in the game
            kit.say(HudSound::SkinTurned);
        }
        s.swing(dt);
        kit.fade(1.0 - s.open);
        // the room and the skin go together
        let aside = (at[0] + size[0] / 2.0 - kit.center()) * (1.0 - s.open);
        s.asks.aside = aside;
        s.asks.panels = 1.0 - s.open;
        color.clone_into(&mut s.behind_wanted);
        s.on_stage = true;
        let age = (time - s.since) as f32;
        let arrives = if s.ready {
            (age / 0.25).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let eased = 1.0 - (1.0 - arrives) * (1.0 - arrives) * (1.0 - arrives);
        if s.ready {
            // it never stands still, not even in the hand of the mouse
            let sway = (age * 0.7).sin() * SWAY;
            let whole = if name == KNIFE { 0.74 } else { 0.95 } * (0.92 + 0.08 * eased) * s.zoom;
            s.view = Display {
                x: aside / kit.center(),
                y: 1.0 - (at[1] + size[1] / 2.0) / 540.0,
                wide: size[0] / kit.width() * whole,
                tall: size[1] / 1080.0 * whole,
                turn: s.turned[0] + sway,
                lift: s.turned[1] + LIFT,
            };
        }
        // The pictures of the game are small: shown at their own size, they stay sharp.
        if arrives >= 1.0 {
            return;
        }
        let picture = self.picture_of(kit, name, color);
        let Some(p) = picture.filter(|p| p.w > 0.0) else {
            return;
        };
        let k = (1.0 / kit.art.unit() * 1.1)
            .min(size[0] / p.w)
            .min(size[1] / p.h);
        let (w, h) = (p.w * k, p.h * k);
        let at = [at[0] + (size[0] - w) / 2.0, at[1] + (size[1] - h) / 2.0];
        let c = cream(1.0 - arrives);
        (kit.art).picture(Some(&p), at, [w, h], c, (false, false));
    }

    /// Over the world and under the menu: the skin has to be in front of the room.
    pub(in crate::app) fn render_showcase(&mut self, light: &Light) {
        let (dt, time) = (self.dt, self.time);
        let m = &mut self.menus;
        let s = &mut m.showcase;
        if !self.ui.menu_open {
            (s.cover, s.panels, s.platform) = (0.0, 0.0, 0.0);
            // out of sight for a while, it gives its memory back
            if !s.key.is_empty() && time - s.checked > 5.0 {
                s.weapon.forget_all();
                s.key.clear();
                (s.asked, s.ready) = (false, false);
            }
            return;
        }
        // the picture behind leaves before the next one comes
        let mut look = |color: &str| {
            let some = (!color.is_empty()).then(|| m.pictures.wallpaper(color));
            some.flatten().map(|i| i.view)
        };
        let mut now = look(&s.behind);
        let next = look(&s.behind_wanted);
        if s.behind == s.behind_wanted {
            s.seen = (s.seen + dt / 0.35).min(1.0);
        } else {
            let same = now == next;
            let gone = same || now.is_none() || {
                s.seen -= dt / 0.12;
                s.seen <= 0.0
            };
            if gone {
                if !same {
                    s.seen = 0.0;
                }
                s.behind.clone_from(&s.behind_wanted);
                now = next;
            }
        }
        if now.is_some() && s.asks.platform > 0.0 {
            // the picture has its own
            s.asks.platform = 1.0 - s.seen;
        }
        s.cover = if self.level.is_menu {
            1.0
        } else {
            s.cover + (s.asks.cover - s.cover) * (1.0 - (-18.0 * dt).exp())
        };
        let goes = 1.0 - (-22.0 * dt).exp();
        s.panels += (s.asks.panels - s.panels) * goes;
        s.platform += (s.asks.platform - s.platform) * goes;
        let room = Room {
            picture: now.as_ref(),
            seen: s.seen,
            aside: s.asks.aside,
            panels: s.panels,
            platform: s.platform,
            cover: s.cover,
            time: (time - self.clock.first.unwrap_or(time)) as f32,
        };
        self.v.room(&room, light.exposure);
        let on_stage = std::mem::take(&mut s.on_stage);
        if !s.ready || !on_stage {
            return;
        }
        let cam = Camera {
            fov_h: FOV,
            ..Default::default()
        };
        let sun = vec3(-0.55, 0.3, 0.78);
        let air: Vec3 = vec3(1.0, 1.0, 1.0) * OPEN_AIR;
        (s.weapon).display(&mut self.v, &cam, light, air, sun, &s.view, dt);
    }
}

//! The settings: general, controls, video and audio. The crosshair has a file of its own.
use super::CONTROLS;
use super::kit::{MenuKit, TOP, UNDER_SUBTABS};
use super::rows::{KeyClick, Span, span};
use crate::app::App;
use crate::app::input::Capture;
use crate::audio::hit_sounds::HitSounds;
use crate::settings::keys::{ACTION_INFOS, Action, Keys, key_name};
use crate::settings::valorant::import_latest;
use crate::text;

/// Sizes of the picture, and their shapes. The first is the one of the monitor.
const SHAPES: [(u32, u32, &str); 22] = [
    (0, 0, "Monitor"),
    (2560, 1440, "16:9"),
    (1920, 1080, "16:9"),
    (1760, 990, "16:9"),
    (1600, 900, "16:9"),
    (1366, 768, "16:9"),
    (1280, 720, "16:9"),
    (2560, 1600, "16:10"),
    (1920, 1200, "16:10"),
    (1728, 1080, "16:10"),
    (1680, 1050, "16:10"),
    (1440, 900, "16:10"),
    (1280, 800, "16:10"),
    (1920, 1440, "4:3"),
    (1600, 1200, "4:3"),
    (1440, 1080, "4:3"),
    (1400, 1050, "4:3"),
    (1280, 960, "4:3"),
    (1152, 864, "4:3"),
    (1024, 768, "4:3"),
    (1350, 1080, "5:4"),
    (1280, 1024, "5:4"),
];

fn volume(kit: &mut MenuKit, name: &str, v: &mut f32) {
    let mut hundred = *v * 100.0;
    if kit.slider(name, &mut hundred, &span(0.0, 100.0, 0), None) {
        *v = hundred / 100.0;
    }
}

fn fps(kit: &mut MenuKit, name: &str, v: &mut f32) {
    let mut n = *v as i32;
    let s = Span {
        zero: Some("Unlimited"),
        ..span(0.0, 500.0, 0)
    };
    if kit.slider_whole(name, &mut n, &s, None) {
        *v = if (1..30).contains(&n) { 30.0 } else { n as f32 };
    }
}

impl App {
    fn import_valorant(&mut self) {
        let notice = match import_latest(&mut self.settings) {
            Err(e) => e,
            Ok(i) => {
                let mut parts = Vec::new();
                if i.sens {
                    parts.push(format!("sens {}", text::digits(self.settings.sens, 3)));
                }
                for (n, name) in [(i.crosshairs, "crosshair"), (i.keys, "custom key")] {
                    if n > 0 {
                        parts.push(format!("{n} {name}{}", if n == 1 { "" } else { "s" }));
                    }
                }
                if parts.is_empty() {
                    parts.push("settings updated".into());
                }
                format!("Imported from VALORANT: {}.", parts.join(", "))
            }
        };
        self.inventory = None;
        self.menus.settings_notice = (notice, self.time);
    }

    /// For whoever plays with the files of that game, and so has it here.
    fn import_side(&mut self, kit: &mut MenuKit) {
        if kit.side("IMPORT FROM VALORANT") {
            kit.ask("import valorant");
        }
        kit.side_text("Copies your sensitivity, crosshairs, key bindings and the other settings both games have from the VALORANT on this PC.");
        let (notice, at) = &self.menus.settings_notice;
        if !notice.is_empty() && self.time - at < 10.0 {
            kit.side_text(notice);
        }
        let asks = "Replaces your sensitivity, crosshairs, key bindings, hold or toggle, auto-equip, weapon hand, blood, tracers and enemy highlight color with those of the last VALORANT account used on this PC.";
        if kit.confirm(
            "import valorant",
            "IMPORT FROM VALORANT",
            asks,
            "IMPORT",
            None,
        ) {
            self.import_valorant();
        }
    }

    pub(super) fn general_page(&mut self, kit: &mut MenuKit) {
        if !self.options.own_weapons {
            self.import_side(kit);
        }
        let chat = key_name(self.key_of(Action::Chat));
        let s = &mut self.settings;
        kit.begin_list("general", TOP);
        kit.section("ACCESSIBILITY");
        kit.on_off_number("Show Enemy Highlight", &mut s.outline, None);
        kit.inside(true);
        kit.enabled(s.outline > 0.0);
        let mut color = s.outline_color as usize;
        // in the order of the highlight of the bots
        let names = [
            "Red (Default)",
            "Purple (Tritanopia)",
            "Yellow (Deuteranopia)",
        ];
        if kit.dropdown("Enemy Highlight Color", &mut color, &names, None, &[]) {
            s.outline_color = color as f32;
        }
        kit.enabled(true);
        kit.inside(false);

        kit.section("MOUSE");
        let hint = "Click the number to write it.";
        kit.slider(
            "Sensitivity: Aim",
            &mut s.sens,
            &span(0.01, 3.0, 3),
            Some(hint),
        );
        let times = span(0.1, 3.0, 3);
        kit.slider(
            "Scoped Sensitivity Multiplier",
            &mut s.scope_sens,
            &times,
            None,
        );
        kit.slider("ADS Sensitivity Multiplier", &mut s.ads_sens, &times, None);

        kit.section("OTHER");
        let hint = "The hand that holds the weapons, the knife and the abilities.";
        kit.pair(
            "First Person Handedness",
            &mut s.left_handed,
            ["Right", "Left"],
            Some(hint),
        );

        kit.section("INTERFACE");
        let hint = "Off: only the crosshair and the kill banner stay.";
        kit.on_off_number("Show HUD", &mut s.show_hud, Some(hint));
        let hint = format!("Off: no message comes up. {chat} still opens it.");
        kit.on_off_number("Show Chat", &mut s.show_chat, Some(&hint));
        let hint = "Off: no kill sound either.";
        kit.on_off_number("Show Kill Banner", &mut s.kill_banner, Some(hint));
        kit.inside(true);
        kit.enabled(s.kill_banner > 0.0);
        if kit.on_off_number("Show Skull in the Default Banner", &mut s.skull, None)
            && let Some(b) = &mut self.fight.banner
        {
            b.skull(s.skull > 0.0);
        }
        kit.enabled(true);
        kit.inside(false);

        kit.section("EFFECTS");
        kit.on_off_number("Show Blood", &mut s.blood, Some("Off: sparks."));
        kit.on_off_number("Show Bullet Tracers", &mut s.tracers, None);
        kit.end_list();
    }

    fn key_rows(&mut self, kit: &mut MenuKit, actions: &[Action]) {
        for a in actions {
            let q = *a as usize;
            let names = self.settings.keys.0[q].map(key_name);
            let waits = self.ui.capture.filter(|c| c.action == q).map(|c| c.place);
            let names = [&*names[0], &*names[1]];
            let click = kit.keys(ACTION_INFOS[q].name, names, waits);
            if self.ui.capture.is_some() {
                continue;
            }
            match click {
                Some(KeyClick::Choose(k)) => self.ui.capture = Some(Capture::new(q, k)),
                Some(KeyClick::Clear(k)) => {
                    self.settings.keys.0[q][k] = 0;
                    self.inventory = None;
                }
                None => {}
            }
        }
    }

    pub(super) fn controls_page(&mut self, kit: &mut MenuKit) {
        kit.side_text("Click a box and press a key, a mouse button or the wheel. Esc cancels, and the right button clears it.");
        if kit.side("RESET KEY BINDINGS") {
            kit.ask("reset keys");
        }
        let text = "Every key of the three pages goes back to the default.";
        if kit.confirm("reset keys", "RESET KEY BINDINGS", text, "RESET", None) {
            self.settings.keys = Keys::default();
            self.inventory = None;
        }
        let sub = self.menus.sub[CONTROLS];
        kit.subtabs(&["ACTIONS", "EQUIPMENT", "INTERFACE"], sub);
        kit.begin_list("controls", UNDER_SUBTABS);
        use Action::*;
        match sub {
            0 => {
                kit.section("MOVEMENT");
                self.key_rows(kit, &[Forward, Back, Left, Right, Walk]);
                kit.on_off_number("Toggle Walk", &mut self.settings.toggle_walk, None);
                self.key_rows(kit, &[Jump, Crouch]);
                kit.on_off_number("Toggle Crouch", &mut self.settings.toggle_crouch, None);
                kit.section("WORLD");
                self.key_rows(kit, &[Use, Spike]);
                kit.section("ABILITIES");
                self.key_rows(kit, &[AbilityC, AbilityQ, AbilityE, Ultimate]);
            }
            1 => {
                kit.section("WEAPONS");
                self.key_rows(kit, &[Fire, Aim]);
                let ways = ["Hold", "Toggle"];
                let s = &mut self.settings;
                kit.pair("Aim Down Sights", &mut s.toggle_aim, ways, None);
                kit.pair("Sniper Rifle Aim", &mut s.toggle_scope, ways, None);
                self.key_rows(kit, &[Reload, Inspect]);
                kit.section("EQUIP");
                self.key_rows(
                    kit,
                    &[
                        Primary,
                        Secondary,
                        Melee,
                        LastWeapon,
                        NextWeapon,
                        PreviousWeapon,
                    ],
                );
                let wraps = &mut self.settings.cycle_wraps;
                let hint = "After the knife comes the primary weapon again.";
                kit.on_off_number(
                    "Cycle to Next/Prev Weapon Wraps Inventory",
                    wraps,
                    Some(hint),
                );
                kit.pair(
                    "Auto-Equip Prioritizes",
                    &mut self.settings.auto_equip,
                    ["Most Recent", "Strongest"],
                    Some("Which weapon comes back after an ability or the charge."),
                );
            }
            _ => {
                kit.section("INTERFACE");
                self.key_rows(kit, &[Map, Shop, Scoreboard, Chat, Restart]);
            }
        }
        kit.end_list();
    }

    /// The window stays as it is: what changes is the size of what is drawn, stretched to it.
    fn resolution_row(&mut self, kit: &mut MenuKit) {
        let (w, h) = self.v.window_size();
        let (w, h) = (w as u32, h as u32);
        let fits = |s: &&(u32, u32, &str)| s.0 <= w && s.1 <= h && (s.0 != w || s.1 != h);
        let all: Vec<_> = SHAPES.iter().filter(fits).collect();
        let name = |s: &&(u32, u32, &str)| {
            let (w, h) = if s.0 == 0 { (w, h) } else { (s.0, s.1) };
            format!("{w} x {h} ({})", s.2)
        };
        let names: Vec<String> = all.iter().map(name).collect();
        let s = &mut self.settings;
        let chosen = (s.resolution_width as u32, s.resolution_height as u32);
        let mut current = all.iter().position(|k| (k.0, k.1) == chosen).unwrap_or(0);
        let hint = "Always stretched to the whole monitor.";
        if kit.dropdown("Resolution", &mut current, &names, Some(hint), &[]) {
            s.resolution_width = all[current].0 as f32;
            s.resolution_height = all[current].1 as f32;
        }
    }

    pub(super) fn video_page(&mut self, kit: &mut MenuKit) {
        kit.begin_list("video", TOP);
        kit.section("DISPLAY");
        self.resolution_row(kit);
        let ((sw, sh), (ww, wh)) = (self.v.screen_size(), self.v.window_size());
        let changes = (sw * wh - ww * sh).abs() > 0.01 * ww * sh;
        let s = &mut self.settings;
        kit.inside(true);
        kit.enabled(changes);
        let hint = if changes {
            "On: the world and the bots are stretched too, and less is seen at the sides. Off: only the interface and the crosshair are."
        } else {
            "Choose a resolution with another shape, such as 4:3, to use it."
        };
        kit.on_off_number("True Stretched Resolution", &mut s.true_stretch, Some(hint));
        kit.enabled(true);
        kit.inside(false);
        let mut scale = s.render_scale as i32;
        let hint = "Of the world only. Below 100: more FPS and less detail. Above it: smoother edges and fewer FPS.";
        let of = Span {
            unit: "%",
            ..span(50.0, 200.0, 0)
        };
        if kit.slider_whole("Render Scale", &mut scale, &of, Some(hint)) {
            s.render_scale = scale as f32;
        }
        let hint = "Locks presentation to your monitor refresh rate to eliminate tearing and smooth frame pacing.";
        kit.on_off_number("VSync", &mut s.vsync, Some(hint));
        kit.section("LIMIT FPS");
        fps(kit, "Max FPS in Game", &mut s.game_fps);
        fps(kit, "Max FPS in Menus", &mut s.menu_fps);
        kit.section("STATS");
        kit.on_off_number("Show FPS and Speed", &mut s.show_info, None);
        kit.end_list();
    }

    pub(in crate::app) fn hit_sound(&mut self, perfect: bool) {
        let s = &self.settings;
        let bots = self.fight.look.as_ref().map(|l| l.sounds());
        (self.menus.hit_sounds).play(
            &mut self.sound,
            s.hit_sound as usize,
            perfect,
            s.hit_volume,
            bots,
        );
    }

    pub(super) fn audio_page(&mut self, kit: &mut MenuKit) {
        kit.begin_list("audio", TOP);
        kit.section("GAME");
        let s = &mut self.settings;
        volume(kit, "Overall Volume", &mut s.volume);
        kit.on_off_number("Announcer and Voices", &mut s.narration, None);
        if !self.has_sound {
            kit.note("No sound device was found.");
        }
        // the songs are beside the data folder that somebody chose
        if self.options.own_weapons {
            return kit.end_list();
        }
        kit.section("RHYTHM");
        volume(kit, "Music Volume", &mut s.music_volume);
        volume(kit, "Hit Volume", &mut s.hit_volume);
        let mut heard = kit.is_settled();
        let mut which = s.hit_sound as usize;
        if kit.dropdown("Hit Sound", &mut which, &HitSounds::names(), None, &[]) {
            s.hit_sound = which as f32;
            heard = true;
        }
        let of = Span {
            unit: " ms",
            ..span(-300.0, 300.0, 0)
        };
        let hint = "Raise it if your perfect shots count as late.";
        kit.slider("Timing Offset", &mut s.music_offset, &of, Some(hint));
        kit.end_list();
        if heard {
            self.hit_sound(true);
        }
    }
}

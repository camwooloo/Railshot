//! What a person chose, kept in a text file with one line for each thing.
pub mod keys;
pub mod valorant;

use crate::math::clamp;
use crate::text::{Reader, short};
use crate::ui::crosshair::Crosshair;
use keys::{ACTION_INFOS, ACTIONS, Action, KEYS, Keys, is_wheel};
use std::path::Path;

pub const MAX_CROSSHAIRS: usize = 15;

/// Yes and no are 1 and 0, as in the file. The values of the game (movement, view, weapons, bots) are not here: neither the menu nor the
/// file can change them.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub sens: f32,
    pub ads_sens: f32,
    pub scope_sens: f32,
    /// 0 hold, 1 toggle.
    pub toggle_crouch: f32,
    pub toggle_walk: f32,
    pub current_crosshair: f32,
    pub show_crosshair: f32,
    /// 0 = unlimited.
    pub game_fps: f32,
    pub menu_fps: f32,
    /// Stretched to the window; 0: the one of the monitor.
    pub resolution_width: f32,
    pub resolution_height: f32,
    /// The world is stretched too, and not only the interface.
    pub true_stretch: f32,
    /// Of the world, in %.
    pub render_scale: f32,
    /// 1: lock presentation to monitor refresh rate (eliminates tearing).
    pub vsync: f32,
    /// Off: only the crosshair and the kill banner stay.
    pub show_hud: f32,
    /// Off: no message comes up; its key still opens the chat, also without the HUD.
    pub show_chat: f32,
    pub show_info: f32,
    pub volume: f32,
    /// Rhythm mode; offset in ms: positive for sound that reaches the ear late.
    pub music_volume: f32,
    pub music_offset: f32,
    /// The video of the song: behind the orbs while playing, and in the beatmap editor.
    pub music_video: f32,
    pub editor_video: f32,
    /// Beatmap editor: orbs stick to the beat grid; off, orbs go exactly where they are put.
    pub editor_snap: f32,
    /// Rhythm mode; hitSound: position in the list of hit_sounds.cpp.
    pub hit_volume: f32,
    pub hit_sound: f32,
    /// Kill banner on each perfect; off, as it covers the orbs.
    pub music_banner: f32,
    /// On bots: 1 blood, 0 sparks.
    pub blood: f32,
    /// What the bullets leave in the air.
    pub tracers: f32,
    pub toggle_aim: f32,
    pub toggle_scope: f32,
    /// 1: the kills of the round go from 1 to 5, the ace, and start again.
    pub loop_kills: f32,
    /// 1: using an ability does not spend it.
    pub endless_abilities: f32,
    /// The hand that holds the weapons: 0 the right one, 1 the left one.
    pub left_handed: f32,
    /// Which weapon comes back after the spike or an ability: 0 the most recent one, 1 the strongest.
    pub auto_equip: f32,
    /// Next and previous weapon: 1 goes around, from the knife to the primary weapon; 0 stops at the ends, as the game comes.
    pub cycle_wraps: f32,
    pub bots_armor: f32,
    /// Only headshots deal damage to bots.
    pub headshot_only: f32,
    pub bots_shoot: f32,
    pub bots_hitboxes: f32,
    /// The announcer and the agents speak.
    pub narration: f32,
    pub kill_banner: f32,
    pub skull: f32,
    /// See BotGun; -1: each one with any of them.
    pub bots_gun: f32,
    /// See kRanks.
    pub bots_rank: f32,
    /// 0 by mode (defense heals, attack does not), 1 always heal to full, 2 never heal.
    pub heal_on_kill: f32,
    /// Kills that win a deathmatch.
    pub deathmatch_goal: f32,
    /// Of a match in rounds: how many win it, and the side one begins on, 0 by chance, 1 with the charge, 2 against it.
    pub rounds_goal: f32,
    pub rounds_side: f32,
    /// See BotHighlight.
    pub outline: f32,
    pub outline_color: f32,
    pub bots_enabled: f32,
    pub bots_count: f32,
    pub bots_mode: f32,
    pub keys: Keys,
    pub crosshairs: Vec<Crosshair>,
    pub bots_near: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sens: 0.4,
            ads_sens: 1.0,
            scope_sens: 1.0,
            toggle_crouch: 0.0,
            toggle_walk: 0.0,
            current_crosshair: 0.0,
            show_crosshair: 1.0,
            game_fps: 240.0,
            menu_fps: 60.0,
            resolution_width: 0.0,
            resolution_height: 0.0,
            true_stretch: 0.0,
            render_scale: 100.0,
            vsync: 0.0,
            show_hud: 1.0,
            show_chat: 1.0,
            show_info: 1.0,
            volume: 0.5,
            music_volume: 0.6,
            music_offset: 0.0,
            music_video: 0.0,
            editor_video: 1.0,
            editor_snap: 0.0,
            hit_volume: 0.6,
            hit_sound: 0.0,
            music_banner: 0.0,
            blood: 1.0,
            tracers: 1.0,
            toggle_aim: 0.0,
            toggle_scope: 1.0,
            loop_kills: 0.0,
            endless_abilities: 0.0,
            left_handed: 0.0,
            auto_equip: 1.0,
            cycle_wraps: 0.0,
            bots_armor: 1.0,
            headshot_only: 0.0,
            bots_shoot: 1.0,
            bots_hitboxes: 0.0,
            narration: 1.0,
            kill_banner: 1.0,
            skull: 1.0,
            bots_gun: 13.0,
            bots_rank: 3.0,
            heal_on_kill: 0.0,
            deathmatch_goal: 40.0,
            rounds_goal: 5.0,
            rounds_side: 0.0,
            outline: 1.0,
            outline_color: 0.0,
            bots_enabled: 0.0,
            bots_count: 3.0,
            bots_mode: 0.0,
            keys: Keys::default(),
            crosshairs: vec![Crosshair::default()],
            bots_near: false,
        }
    }
}

/// Start of the key lines: key.jump=32 0
const KEY_PREFIX: &str = "key.";

impl Settings {
    /// Everything in the file with its name and limits, in its order.
    pub(crate) fn fields(&mut self) -> [(&'static str, &mut f32, f32, f32); 50] {
        [
            ("sens", &mut self.sens, 0.001, 10.0),
            ("ads_sens", &mut self.ads_sens, 0.01, 10.0),
            ("scope_sens", &mut self.scope_sens, 0.01, 10.0),
            ("toggle_crouch", &mut self.toggle_crouch, 0.0, 1.0),
            ("toggle_walk", &mut self.toggle_walk, 0.0, 1.0),
            ("show_crosshair", &mut self.show_crosshair, 0.0, 1.0),
            ("current_crosshair", &mut self.current_crosshair, 0.0, 99.0),
            ("game_fps", &mut self.game_fps, 0.0, 500.0),
            ("menu_fps", &mut self.menu_fps, 0.0, 500.0),
            ("resolution_width", &mut self.resolution_width, 0.0, 16384.0),
            (
                "resolution_height",
                &mut self.resolution_height,
                0.0,
                16384.0,
            ),
            ("true_stretch", &mut self.true_stretch, 0.0, 1.0),
            ("render_scale", &mut self.render_scale, 50.0, 200.0),
            ("vsync", &mut self.vsync, 0.0, 1.0),
            ("toggle_aim", &mut self.toggle_aim, 0.0, 1.0),
            ("toggle_scope", &mut self.toggle_scope, 0.0, 1.0),
            ("loop_kills", &mut self.loop_kills, 0.0, 1.0),
            ("endless_abilities", &mut self.endless_abilities, 0.0, 1.0),
            ("left_handed", &mut self.left_handed, 0.0, 1.0),
            ("auto_equip", &mut self.auto_equip, 0.0, 1.0),
            ("cycle_wraps", &mut self.cycle_wraps, 0.0, 1.0),
            ("volume", &mut self.volume, 0.0, 1.0),
            ("narration", &mut self.narration, 0.0, 1.0),
            ("music_volume", &mut self.music_volume, 0.0, 1.0),
            ("music_offset_ms", &mut self.music_offset, -300.0, 300.0),
            ("hit_volume", &mut self.hit_volume, 0.0, 1.0),
            ("hit_sound", &mut self.hit_sound, 0.0, 99.0),
            ("music_video", &mut self.music_video, 0.0, 1.0),
            ("editor_video", &mut self.editor_video, 0.0, 1.0),
            ("editor_snap", &mut self.editor_snap, 0.0, 1.0),
            ("music_banner", &mut self.music_banner, 0.0, 1.0),
            ("blood", &mut self.blood, 0.0, 1.0),
            ("tracers", &mut self.tracers, 0.0, 1.0),
            ("show_hud", &mut self.show_hud, 0.0, 1.0),
            ("show_chat", &mut self.show_chat, 0.0, 1.0),
            ("show_info", &mut self.show_info, 0.0, 1.0),
            ("bots_weapon", &mut self.bots_gun, -1.0, 19.0),
            ("bots_rank", &mut self.bots_rank, 0.0, 8.0),
            ("heal_on_kill", &mut self.heal_on_kill, 0.0, 2.0),
            ("deathmatch_goal", &mut self.deathmatch_goal, 5.0, 100.0),
            ("rounds_goal", &mut self.rounds_goal, 2.0, 13.0),
            ("rounds_side", &mut self.rounds_side, 0.0, 2.0),
            ("bots_armor", &mut self.bots_armor, 0.0, 1.0),
            ("headshot_only", &mut self.headshot_only, 0.0, 1.0),
            ("bots_hitboxes", &mut self.bots_hitboxes, 0.0, 1.0),
            ("kill_banner", &mut self.kill_banner, 0.0, 1.0),
            ("skull", &mut self.skull, 0.0, 1.0),
            ("outline", &mut self.outline, 0.0, 1.0),
            ("outline_color", &mut self.outline_color, 0.0, 2.0),
            ("bots_shoot", &mut self.bots_shoot, 0.0, 1.0),
        ]
    }

    pub fn crosshair(&self) -> &Crosshair {
        &self.crosshairs[self.current_crosshair as usize]
    }

    /// False: there is no such file.
    pub fn load(&mut self, file: &Path) -> bool {
        let Ok(text) = std::fs::read(file) else {
            return false;
        };
        let mut crosshairs = Vec::new();
        let mut read = [false; ACTIONS];
        for line in String::from_utf8_lossy(&text).lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            if name == "crosshair" {
                if let Some((name, code)) = value.split_once('\t')
                    && crosshairs.len() < MAX_CROSSHAIRS
                    && let Ok(c) = Crosshair::read(code, name)
                {
                    crosshairs.push(c);
                }
                continue;
            }
            let mut value = Reader::new(value);
            if let Some(name) = name.strip_prefix(KEY_PREFIX) {
                let of = |k: i32| if k > 0 && k < KEYS { k } else { 0 };
                let at = ACTION_INFOS.iter().position(|a| a.key == name);
                if let (Some(at), Some(a), Some(b)) = (at, value.i32(), value.i32()) {
                    read[at] = true;
                    self.keys.0[at] = [of(a), of(b)];
                }
                continue;
            }
            if let Some(v) = value.f32()
                && let Some((_, target, lo, hi)) = self.fields().into_iter().find(|f| f.0 == name)
            {
                *target = clamp(v, lo, hi);
            }
        }
        // who already had something on one side of the wheel does not get a weapon on the other
        let wheel = [Action::NextWeapon as usize, Action::PreviousWeapon as usize];
        let taken = |o: usize| read[o] && self.keys.0[o].into_iter().any(is_wheel);
        if wheel.iter().all(|i| !read[*i]) && (0..ACTIONS).any(taken) {
            wheel.into_iter().for_each(|i| self.keys.0[i] = [0; 2]);
        }
        // an action newer than the file does not take a key that already does something
        for i in 0..ACTIONS {
            let keys = &mut self.keys.0;
            let k = keys[i][0];
            if !read[i] && k != 0 && (0..ACTIONS).any(|o| read[o] && keys[o].contains(&k)) {
                keys[i][0] = 0;
            }
        }
        if !crosshairs.is_empty() {
            self.crosshairs = crosshairs;
        }
        let last = (self.crosshairs.len() - 1) as f32;
        self.current_crosshair = self.current_crosshair.min(last).floor();
        true
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let mut t = String::new();
        for (name, v, ..) in self.clone().fields() {
            t += &format!("{name}={}\n", short(*v));
        }
        for (a, k) in ACTION_INFOS.iter().zip(&self.keys.0) {
            t += &format!("{KEY_PREFIX}{}={} {}\n", a.key, k[0], k[1]);
        }
        for c in &self.crosshairs {
            t += &format!("crosshair={}\t{}\n", c.name, c.write());
        }
        crate::files::save(file, t.as_bytes())
    }
}

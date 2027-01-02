//! Rules of the match: when there are bots, how they behave and what a kill is worth.
use crate::bots::{BotGun, BotRules, BotsMode};
use crate::drills::DrillPlace;
use crate::maps::level::Level;
use crate::modes::ranks::apply_rank;
use crate::settings::Settings;

/// Life and armor added.
pub const FULL_LIFE: f32 = 150.0;
/// Seconds.
pub const RESPAWN_DELAY: f64 = 1.2;

#[derive(Clone, Debug, Default)]
pub enum GameMode {
    /// A map to walk on and shoot, alone: the enemies are those of its drills.
    #[default]
    OpenMap,
    /// Skins map: five still targets that never shoot.
    SkinsRange,
    /// A drill of a map, which brings its own rules for the bots. `heals`: a kill gives all the life back.
    Drill { bots: Box<BotRules>, heals: bool },
    /// Shoot the orbs of a song. No bots, and the magazine never empties.
    Rhythm,
}

impl GameMode {
    pub fn of(level: &Level) -> Self {
        if level.screen.is_some() {
            return Self::Rhythm;
        }
        if let Some(DrillPlace { bots, heals, .. }) = &level.drill {
            return Self::Drill {
                bots: Box::new(bots.clone()),
                heals: *heals,
            };
        }
        if level.is_skins_range {
            Self::SkinsRange
        } else {
            Self::OpenMap
        }
    }

    pub fn has_bots(&self, s: &Settings) -> bool {
        match self {
            Self::OpenMap => s.bots_enabled > 0.0,
            Self::Rhythm => false,
            _ => true,
        }
    }

    pub fn bot_rules(&self, s: &Settings, player_alive: bool) -> BotRules {
        let mut r = match self {
            Self::Rhythm => return BotRules::default(),
            Self::Drill { bots, .. } => BotRules::clone(bots),
            _ => open_map(s),
        };
        r.armor = s.bots_armor > 0.0 || r.everyone;
        // the deathmatch keeps the rules of the game
        r.headshot_only = s.headshot_only > 0.0 && !r.everyone;
        r.shoot_back = r.everyone || (s.bots_shoot > 0.0 && player_alive);
        r.player_out = r.everyone && !player_alive;
        apply_rank(&mut r, s.bots_rank as usize);
        if matches!(self, Self::SkinsRange) {
            r.living = 5;
            r.mode = BotsMode::StandStill;
            r.shoot_back = false;
        }
        r
    }

    /// Like the deathmatch kit.
    pub fn life_after_kill(&self, life: f32, s: &Settings) -> f32 {
        let (heals, everyone) = match self {
            Self::Drill { heals, bots } => (*heals, bots.everyone),
            _ => (true, false),
        };
        let heals = match s.heal_on_kill {
            on if on >= 1.5 && !everyone => false,
            on if on >= 0.5 && !everyone => true,
            _ => heals,
        };
        if heals { FULL_LIFE } else { life }
    }

    pub fn endless_magazine(&self, s: &Settings) -> bool {
        match self {
            Self::Drill { bots, .. } => s.drill_ammo == 0.0 && !bots.everyone,
            Self::Rhythm => true,
            _ => false,
        }
    }

    pub fn endless_reserve(&self, s: &Settings) -> bool {
        match self {
            Self::Drill { bots, .. } => s.drill_ammo < 2.0 && !bots.everyone,
            Self::Rhythm => false,
            _ => true,
        }
    }
}

fn open_map(s: &Settings) -> BotRules {
    const MODES: [BotsMode; 5] = [
        BotsMode::Blended,
        BotsMode::StandStill,
        BotsMode::MoveAfterShooting,
        BotsMode::BackAndForth,
        BotsMode::Peeking,
    ];
    let (dist_min, dist_max) = if s.bots_near {
        (200.0, 520.0)
    } else {
        (600.0, 3500.0)
    };
    let guns = match usize::try_from(s.bots_gun as i32) {
        Ok(g) => vec![BotGun::at(g)],
        Err(_) => BotGun::all().to_vec(),
    };
    BotRules {
        living: s.bots_count as i32,
        mode: MODES[(s.bots_mode as usize).min(MODES.len() - 1)],
        dist_min,
        dist_max,
        respawn: 1.0,
        reaction: 0.585,
        error: 6.5,
        head: 0.22,
        control: 0.61,
        guns,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drill(heals: bool, everyone: bool) -> GameMode {
        let bots = BotRules {
            everyone,
            ..BotRules::default()
        };
        GameMode::Drill {
            bots: Box::new(bots),
            heals,
        }
    }

    #[test]
    fn healing_follows_the_setting_except_in_a_deathmatch() {
        let with = |heal_on_kill| Settings {
            heal_on_kill,
            headshot_only: 1.0,
            ..Settings::default()
        };
        let after = |m: &GameMode, v| m.life_after_kill(40.0, &with(v));
        let (attack, deathmatch) = (drill(false, false), drill(true, true));
        assert_eq!(
            [0.0, 1.0, 2.0].map(|v| after(&attack, v)),
            [40.0, FULL_LIFE, 40.0]
        );
        assert_eq!(
            [0.0, 1.0, 2.0].map(|v| after(&GameMode::OpenMap, v)),
            [FULL_LIFE, FULL_LIFE, 40.0]
        );
        assert_eq!(after(&deathmatch, 2.0), FULL_LIFE);
        assert!(attack.bot_rules(&with(0.0), true).headshot_only);
        assert!(!deathmatch.bot_rules(&with(0.0), true).headshot_only);
    }
}

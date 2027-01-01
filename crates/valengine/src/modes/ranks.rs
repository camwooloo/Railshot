//! How well the bots that shoot play, by the ranks of the game. The game has no such table: the one in the middle, Gold, is the
//! reference measurement in `BotRules`, and the others are a choice of the original. A mode writes its rules for Gold.
use crate::bots::BotRules;

pub struct RankSkill {
    pub name: &'static str,
    /// Seconds.
    pub reaction: f32,
    /// Degrees of the first aim.
    pub error: f32,
    /// Fractions: bursts at the head, recoil held.
    pub head: f32,
    pub control: f32,
    /// Shots of a sniper rifle that hit.
    pub sniper: f32,
    /// Seconds to close the aim in, and the degrees left at the end.
    pub settle: f32,
    pub final_error: f32,
}

const fn rank(name: &'static str, n: [f32; 7]) -> RankSkill {
    RankSkill {
        name,
        reaction: n[0],
        error: n[1],
        head: n[2],
        control: n[3],
        sniper: n[4],
        settle: n[5],
        final_error: n[6],
    }
}

pub const RANKS: [RankSkill; 9] = [
    rank("Iron", [0.95, 11.0, 0.07, 0.30, 0.45, 0.65, 1.5]),
    rank("Bronze", [0.82, 9.3, 0.11, 0.40, 0.57, 0.52, 1.15]),
    rank("Silver", [0.70, 7.8, 0.16, 0.51, 0.69, 0.40, 0.8]),
    rank("Gold", [0.585, 6.5, 0.22, 0.61, 0.80, 0.30, 0.5]),
    rank("Platinum", [0.51, 5.5, 0.28, 0.69, 0.84, 0.26, 0.42]),
    rank("Diamond", [0.44, 4.5, 0.34, 0.76, 0.88, 0.22, 0.35]),
    rank("Ascendant", [0.38, 3.5, 0.41, 0.82, 0.91, 0.18, 0.29]),
    rank("Immortal", [0.32, 2.6, 0.49, 0.88, 0.94, 0.15, 0.23]),
    rank("Radiant", [0.26, 1.8, 0.58, 0.93, 0.97, 0.12, 0.17]),
];
pub const GOLD: usize = 3;

pub fn apply_rank(r: &mut BotRules, which: usize) {
    let (k, gold) = (&RANKS[which.min(RANKS.len() - 1)], &RANKS[GOLD]);
    r.slower = k.reaction / gold.reaction;
    r.reaction *= r.slower;
    r.error *= k.error / gold.error;
    r.head = (r.head * k.head / gold.head).min(0.85);
    r.control = 1.0 - (1.0 - r.control) * (1.0 - k.control) / (1.0 - gold.control);
    r.misses = (1.0 - k.sniper) / (1.0 - gold.sniper);
    r.settle = k.settle;
    r.final_error = k.final_error;
}

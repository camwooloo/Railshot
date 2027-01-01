//! When the announcer and the agents speak, by the rules of the voice components of the game. Only decides: the lines are played by the
//! narrator. A mode with rounds tells how many enemies are left; in one without end, each five kills count as a team.
use crate::random::Random;

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceLine {
    pub announcer: bool,
    /// In order: the first one this voice has.
    pub moments: Vec<String>,
    /// While it speaks, a voice at 0 or 1 only stops for a line of 2 or more; at 2, for one of 3 or more; from 3 on, for another as high.
    /// What cannot stop it is not said: that is why several kills in a row have a single line. See `interrupts`.
    pub priority: i32,
    /// For the announcer to finish.
    pub waits: bool,
    /// Seconds.
    pub delay: f32,
    /// Whatever this voice was still saying about the round before.
    pub cuts: bool,
    /// Seconds it may wait for the voice to finish, when it cannot stop it.
    pub patience: f32,
}

/// BaseVOComponent. Pain, which is 0, gives way to anything else: ours.
pub fn interrupts(priority: i32, speaking: i32) -> bool {
    match speaking {
        ..=0 => priority > 0,
        3.. => priority >= speaking,
        _ => priority > speaking.max(1),
    }
}

#[derive(Clone, Debug)]
pub struct KillFacts {
    /// File of its agent.
    pub victim: String,
    pub head: bool,
    pub knife: bool,
    /// The weapon has a voice of its own, which replaces the one of the agent.
    pub skin_speaks: bool,
    /// Of the player.
    pub life: f32,
    /// Enemies of the round; negative: no rounds.
    pub left: i32,
    /// With nobody left the round is won; not with a spike still to defuse.
    pub wins: bool,
}

impl Default for KillFacts {
    fn default() -> Self {
        Self {
            victim: String::new(),
            head: false,
            knife: false,
            skin_speaks: false,
            life: 100.0,
            left: -1,
            wins: true,
        }
    }
}

const TEAM: i32 = 5;
/// EffortCooldownSeconds.
const EFFORT_COOLDOWN: f32 = 0.6;
/// Life that makes the agent say it almost died.
const BARELY: f32 = 33.0;

fn agent(moments: &[&str]) -> VoiceLine {
    VoiceLine {
        announcer: false,
        moments: moments.iter().map(|m| (*m).into()).collect(),
        priority: 1,
        waits: false,
        delay: 0.0,
        cuts: false,
        patience: 0.0,
    }
}

/// Over everything else of its own, once the announcer is done.
fn after(moments: &[&str]) -> VoiceLine {
    VoiceLine {
        priority: 3,
        waits: true,
        ..agent(moments)
    }
}

fn announcer(moment: &str) -> VoiceLine {
    VoiceLine {
        announcer: true,
        priority: 3,
        ..agent(&[moment])
    }
}

#[derive(Clone)]
pub struct Narration {
    kills: i32,
    left: i32,
    /// Of the last time it was begun.
    kills_at_defuse: i32,
    /// Already said in this round.
    late: bool,
    resumed: bool,
    clock: Option<f32>,
    since_effort: f32,
    last_start: String,
    random: Random,
}

impl Narration {
    /// Of another match.
    pub fn new(seed: u32) -> Self {
        Self {
            kills: 0,
            left: -1,
            kills_at_defuse: -1,
            late: false,
            resumed: false,
            clock: None,
            since_effort: 9.0,
            last_start: String::new(),
            random: Random::new(seed),
        }
    }

    /// Of this life.
    pub fn kills(&self) -> i32 {
        self.kills
    }

    fn begin(&mut self) {
        self.kills = 0;
        self.left = -1;
        self.kills_at_defuse = -1;
        self.clock = None;
        self.late = false;
        self.resumed = false;
    }

    /// The round begins with the spike on the ground, instead of `start`. In the game these come when it is planted, by whoever planted
    /// it; here it is already there when the round starts.
    pub fn planted(&mut self, ours: bool) -> Vec<VoiceLine> {
        self.begin();
        let mut r = vec![announcer("spike-planted")];
        if ours {
            r.push(after(&["spike-planted"]));
        }
        if let Some(last) = r.last_mut() {
            last.cuts = true;
        }
        r
    }

    /// The player begins to defuse it. `left`: seconds until it explodes.
    pub fn defuse(&mut self, left: f32) -> Vec<VoiceLine> {
        let before = std::mem::replace(&mut self.kills_at_defuse, self.kills);
        if left as i32 <= 10 {
            return if std::mem::replace(&mut self.late, true) {
                Vec::new()
            } else {
                vec![agent(&["defuse-late"])]
            };
        }
        // back to it after killing who was in the way
        if before < 0 || self.kills <= before || std::mem::replace(&mut self.resumed, true) {
            return Vec::new();
        }
        vec![VoiceLine {
            patience: 5.0,
            ..agent(&["defuse-resume"])
        }]
    }

    /// The player defused it, or theirs exploded; `left`: enemies still alive. The round is won here, and not by the last kill: whoever
    /// was alone against two or more hears the clutch now.
    pub fn won_by_spike(&mut self, defused: bool, left: i32) -> Vec<VoiceLine> {
        let mut r = Vec::new();
        if self.kills + left.max(0) >= 2 {
            r.push(announcer("clutch"));
        }
        // the agent only says it with nobody left to fight, as in the game
        if defused && left == 0 {
            r.push(after(&["defused"]));
        }
        r
    }

    /// The round begins; `ahead`: rounds won minus rounds lost. The line about how the match is going comes once each time that changes;
    /// the others are the common ones.
    pub fn start(&mut self, defense: bool, ahead: i32) -> Vec<VoiceLine> {
        self.begin();
        // MatchWinningLosingTied
        let known = matches!(ahead.abs(), 0 | 3..=5 | 10..);
        let mut state = String::from(if defense {
            "start-defense"
        } else {
            "start-attack"
        });
        state += match ahead.signum() {
            1 => "-winning",
            -1 => "-losing",
            _ => "",
        };
        let line = if !known || state == self.last_start {
            agent(&["start", &state])
        } else {
            let line = agent(&[&state, "start"]);
            self.last_start = state;
            line
        };
        vec![VoiceLine { cuts: true, ..line }]
    }

    pub fn kill(&mut self, k: &KillFacts) -> Vec<VoiceLine> {
        self.kills += 1;
        let mut r = Vec::new();
        let turn = if k.left < 0 {
            (self.kills - 1) % TEAM + 1
        } else {
            self.kills
        };
        let says = if k.left == 0 && !k.wins {
            let times = match turn {
                3 => "triple",
                4 => "quadra",
                TEAM => "ace",
                _ if k.knife => "knife",
                _ => "kill",
            };
            agent(&[times, "kill"])
        } else if turn == TEAM {
            // the announcer only calls an ace after a round of five, which no mode here has
            if k.left == 0 {
                r.push(announcer("clutch"));
            }
            after(&["ace", "kill"])
        } else if k.left == 0 && self.kills >= 2 {
            // alone against two or more
            r.push(announcer("clutch"));
            after(&["clutch", "last"])
        } else if k.left == 0 {
            if k.knife {
                after(&["last-knife", "last"])
            } else if k.life <= BARELY {
                after(&["barely", "last"])
            } else if self.random.bits() % 2 != 0 {
                after(&[&format!("last {}", k.victim), "last"])
            } else {
                after(&["last"])
            }
        } else if turn == 3 {
            agent(&["triple", "kill"])
        } else if turn == 4 {
            agent(&["quadra", "kill"])
        } else if k.knife {
            agent(&["knife", "kill"])
        } else {
            // InRoundKill_RandomWeight: the victim, a group of agents (which has no lines here) or the headshot
            match self.random.bits() % 3 {
                0 => agent(&[&format!("kill {}", k.victim), "kill"]),
                2 if k.head => agent(&["headshot", "kill"]),
                _ => agent(&["kill"]),
            }
        };
        if !k.skin_speaks {
            r.push(says);
        }
        r
    }

    /// Once per frame while the round runs. `clock`: seconds left, when there is a limit.
    pub fn step(&mut self, dt: f32, left: i32, clock: Option<f32>) -> Vec<VoiceLine> {
        let mut r = Vec::new();
        self.since_effort += dt;
        if left == 1 && self.left > 1 {
            r.push(announcer("last-enemy"));
        }
        self.left = left;
        let before = std::mem::replace(&mut self.clock, clock);
        if let (Some(now), Some(before), true) = (clock, before, left != 0) {
            for (mark, moment) in [(30.0, "30-seconds"), (10.0, "10-seconds")] {
                if now <= mark && before > mark {
                    r.push(announcer(moment));
                }
            }
        }
        r
    }

    /// The player, and stays alive.
    pub fn hurt(&mut self, damage: f32) -> Vec<VoiceLine> {
        if self.since_effort < EFFORT_COOLDOWN {
            return Vec::new();
        }
        self.since_effort = 0.0;
        let (moment, delay) = match damage as i32 {
            75.. => ("pain-high", 0.0),
            20.. => ("pain-medium", 0.0),
            _ => ("pain-light", 0.25),
        };
        // always heard, and any other line may come over it
        vec![VoiceLine {
            priority: 0,
            delay,
            cuts: true,
            ..agent(&[moment])
        }]
    }

    pub fn died(&mut self) -> Vec<VoiceLine> {
        self.kills = 0;
        vec![VoiceLine {
            priority: 6,
            ..agent(&["death"])
        }]
    }
}

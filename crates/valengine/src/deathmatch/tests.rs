use super::*;
use crate::bots::Bots;
use crate::physics::collision::Blocks;
use crate::player::movement::{MovementSettings, STEP, step_movement};

/// A yard of 60 by 60 metres with walls all over it, so that nobody sees far.
pub(crate) fn yard() -> World {
    let mut w = World::default();
    let mut add = |lo: [f32; 3], hi: [f32; 3]| {
        let b = Box3 {
            min: vec3(lo[0], lo[1], lo[2]),
            max: vec3(hi[0], hi[1], hi[2]),
        };
        w.add_box(&b, Blocks::Everything, 0);
    };
    const R: f32 = 3000.0;
    add([-R, -R, -50.0], [R, R, 0.0]);
    for s in [-1.0f32, 1.0] {
        let (a, b) = if s < 0.0 {
            (-R - 50.0, -R)
        } else {
            (R, R + 50.0)
        };
        add([a, -R, 0.0], [b, R, 500.0]);
        add([-R, a, 0.0], [R, b, 500.0]);
    }
    for x in -2..=2 {
        for y in -2..=2 {
            let (x, y) = (x as f32 * 1100.0, y as f32 * 1100.0);
            add([x - 350.0, y - 40.0, 0.0], [x + 350.0, y + 40.0, 400.0]);
            add([x - 40.0, y + 40.0, 0.0], [x + 40.0, y + 420.0, 400.0]);
        }
    }
    w.prepare();
    w
}

struct Match {
    world: World,
    d: Deathmatch,
    bots: Bots,
    player: Player,
    life: f32,
    /// Seconds of each life of the player, without those in which it waits to come back.
    lives: Vec<f32>,
    kills: usize,
}

impl Match {
    fn new(seed: u32) -> Self {
        let world = yard();
        let mut ways = Ways::default();
        ways.find(&world, &[vec3(550.0, 550.0, 0.0)]);
        let starts = starts::find(&world, &ways, vec3(550.0, 550.0, 0.0));
        let mut d = Deathmatch::new(starts, Arc::new(ways), 100);
        d.shelters = true;
        d.reset(seed, &world);
        let mut bots = Bots::default();
        bots.arm(&Default::default());
        bots.reset(seed);
        bots.rules = Deathmatch::place().bots;
        let player = Player {
            pos: d.stand().feet + up(1.0),
            ..Default::default()
        };
        Self {
            world,
            d,
            bots,
            player,
            life: 150.0,
            lives: vec![0.0],
            kills: 0,
        }
    }

    /// The player stands where it is put, and comes back as soon as it may.
    fn step(&mut self) {
        let mov = MovementSettings::default();
        let stands = Command::default();
        step_movement(&mut self.player, &stands, &mov, &self.world, STEP, &[]);
        self.d.confine(&mut self.player);
        self.bots.rules.player_out = self.life <= 0.0;
        let (w, p) = (&self.world, &self.player);
        self.bots.step(w, p, &mov, STEP, Some(&mut self.d), None);
        self.kills += std::mem::take(&mut self.bots.kills).len();
        if self.life > 0.0 && self.d.wait() <= 0.0 {
            *self.lives.last_mut().unwrap() += STEP;
        }
        for s in std::mem::take(&mut self.bots.shots) {
            if self.life > 0.0 && !self.d.is_safe() {
                self.life -= s.damage;
                if self.life <= 0.0 {
                    self.d.killed_by(s.who);
                    self.d.player_died();
                }
            }
        }
        if self.d.may_return() {
            self.d.come_back();
            self.player = Player {
                pos: self.d.stand().feet + up(1.0),
                ..Default::default()
            };
            self.life = 150.0;
            self.lives.push(0.0);
        }
    }
}

#[test]
fn who_does_nothing_lives_through_the_first_seconds() {
    for seed in 1..4 {
        let mut m = Match::new(seed);
        for _ in 0..(90.0 / STEP) as usize {
            m.step();
        }
        let (_, whole) = m.lives.split_last().unwrap();
        let least = whole.iter().copied().fold(99.0, f32::min);
        println!("seed {seed}: kills {} lives {whole:.1?}", m.kills);
        assert!(least > SAFE, "{least}");
        // and the others do fight
        assert!(m.kills > 15, "{}", m.kills);
        let deaths: i32 = (1..FIGHTERS).map(|k| m.d.fighter(k).deaths).sum();
        assert_eq!(deaths as usize, m.kills);
    }
}

#[test]
fn places_to_come_back_at_are_apart_and_hidden() {
    let m = Match::new(1);
    let s = m.d.starts();
    assert!(s.len() >= 14, "{}", s.len());
    let eyes = |k: usize| s[k].feet + up(EYES);
    let mut seen = 0;
    for a in 0..s.len() {
        for b in 0..a {
            assert!(length(s[a].feet - s[b].feet) > 600.0);
            seen += usize::from(m.world.sees(eyes(a), eyes(b)));
        }
    }
    let pairs = s.len() * (s.len() - 1) / 2;
    println!("{} places, {seen} of {pairs} see each other", s.len());
    assert!(seen * 4 < pairs);
}

#[test]
fn the_first_to_the_goal_wins() {
    let mut m = Match::new(5);
    m.d.set_goal(12);
    m.d.reset(5, &m.world);
    let mut calls = Vec::new();
    for _ in 0..(300.0 / STEP) as usize {
        m.step();
        calls.append(&mut m.d.calls);
        if m.d.ended() {
            break;
        }
    }
    let best = m.d.standings()[0];
    assert_eq!(m.d.fighter(best).kills, 12);
    let left: Vec<i32> = calls
        .iter()
        .filter_map(|c| match c {
            Call::Left(n, _) => Some(*n),
            Call::Minute => None,
        })
        .collect();
    assert_eq!(left, [10, 5, 1]);
    assert!(!m.d.news().text.is_empty() && !m.d.over());
}

#[test]
fn a_pack_lies_where_somebody_fell() {
    let mut m = Match::new(1);
    m.d.skip_countdown();
    m.step();
    m.d.slain(0, Bot::PLAYER);
    let p = m.d.packs()[0];
    assert_eq!(m.d.fighter(0).streak, 1);
    assert!(!m.d.took_pack());
    m.player.pos = p.at - up(PACK_HEIGHT);
    m.d.confine(&mut m.player);
    assert!(m.d.took_pack() && m.d.packs().is_empty());
}

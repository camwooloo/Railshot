use super::*;
use crate::bots::Bots;
use crate::deathmatch::tests::yard;
use crate::player::movement::{MovementSettings, STEP, step_movement};
use money::Deal;

struct Match {
    world: World,
    d: Rounds,
    bots: Bots,
    player: Player,
    life: f32,
    calls: Vec<Call>,
}

impl Match {
    /// The player stands where the round put it.
    fn new(seed: u32) -> Self {
        let world = yard();
        let mut ways = Ways::default();
        let home = Stand {
            feet: vec3(-2600.0, -2600.0, 0.0),
            yaw: 0.0,
        };
        ways.find(&world, &[home.feet]);
        let field = Field::find(&world, &ways, &Default::default(), home).unwrap();
        let mut d = Rounds::new(Arc::new(field), Arc::new(ways));
        d.reset(seed, &world);
        let mut bots = Bots::default();
        bots.arm(&Default::default());
        bots.reset(seed);
        bots.rules = Rounds::place().bots;
        let mut m = Self {
            world,
            d,
            bots,
            player: Player::default(),
            life: 100.0,
            calls: Vec::new(),
        };
        m.stand();
        m
    }

    fn stand(&mut self) {
        self.player = Player {
            pos: self.d.stand().feet + up(1.0),
            ..Default::default()
        };
        self.life = 100.0;
        self.bots.begin_round();
        self.d.cleared();
    }

    fn step(&mut self) {
        let mov = MovementSettings::default();
        let stands = Command::default();
        step_movement(&mut self.player, &stands, &mov, &self.world, STEP, &[]);
        self.d.confine(&mut self.player);
        self.bots.rules.player_out = self.life <= 0.0;
        let (w, p) = (&self.world, &self.player);
        self.bots.step(w, p, &mov, STEP, Some(&mut self.d), None);
        for s in std::mem::take(&mut self.bots.shots) {
            if s.damage > 0.0 && self.life > 0.0 && !self.d.is_safe() {
                self.life -= s.damage;
                if self.life <= 0.0 {
                    self.d.killed_by(s.who);
                    self.d.player_died();
                }
            }
        }
        if let Some(s) = self.d.charge()
            && s.blast() > 0.0
        {
            let (at, r) = (s.pos(), s.blast());
            self.bots.blast(at, r, Some(&mut self.d));
        }
        // somebody who just stands there has no use for it
        self.d.drop_charge();
        let calls = self.d.take_calls();
        if calls.contains(&Call::Round) {
            self.stand();
        }
        self.calls.extend(calls);
    }

    fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as i32 {
            self.step();
        }
    }
}

#[test]
fn every_map_has_room_for_two_sides() {
    let m = Match::new(1);
    let f = m.d.field();
    assert!(!f.goals.is_empty() && f.goals.len() <= 2);
    for s in &f.starts {
        assert_eq!(s.len(), TEAM);
    }
    assert!(flat(f.starts[0][0].feet, f.starts[1][0].feet) > 2500.0);
    for g in &f.goals {
        assert!(!g.spots.is_empty() && g.posts.len() >= 3, "{}", g.name);
        assert!(g.spots.iter().all(|s| g.holds(*s)));
    }
}

#[test]
fn a_match_goes_on_to_its_end() {
    let mut how = Vec::new();
    for seed in 1..=3 {
        let mut m = Match::new(seed);
        let mut seconds = 0.0;
        while !m.d.is_match_over() {
            m.play(5.0);
            seconds += 5.0;
            assert!(seconds < 9.0 * 190.0, "it never ends: {:?}", m.d.score);
        }
        let [a, b] = m.d.rounds_won();
        assert!(a.max(b) == TO_WIN && a + b == m.d.round());
        let swaps = m.calls.iter().filter(|c| **c == Call::Swapped).count();
        assert_eq!(swaps as i32, (m.d.round() - 1) / (TO_WIN - 1));
        how.extend(m.calls.iter().copied());
        println!("{seed}: {a}:{b} in {seconds} s, {:?}", m.d.fighters);
    }
    let of = |f: &dyn Fn(&Call) -> bool| how.iter().filter(|c| f(c)).count();
    let rounds = of(&|c| *c == Call::Round);
    let plants = of(&|c| matches!(c, Call::Planted(_)));
    let time = of(&|c| matches!(c, Call::Won(_, How::Time)));
    let ends = [How::Eliminated, How::Defused, How::Exploded]
        .map(|h| of(&|c| matches!(c, Call::Won(_, x) if *x == h)));
    println!("{rounds} rounds, {plants} plants, {time} ran out, {ends:?}");
    assert!(plants * 4 >= rounds, "{plants} of {rounds}");
    assert!(time * 4 <= rounds, "{time} of {rounds}");
}

#[test]
fn nobody_hurts_their_own_side() {
    let mut m = Match::new(5);
    for _ in 0..(60.0 / STEP) as i32 {
        m.step();
        for k in std::mem::take(&mut m.bots.kills) {
            assert_ne!(side_of(k.by + 1), side_of(k.who + 1));
        }
        for b in m.bots.list.iter().filter(|b| b.alive && b.fights()) {
            if let Ok(foe) = usize::try_from(b.foe) {
                assert_ne!(m.bots.list[foe].team, b.team);
            } else {
                assert_eq!(b.team, 1);
            }
        }
    }
}

#[test]
fn the_player_plants_and_the_others_get_the_charge_when_it_falls() {
    let mut m = Match::new(1);
    while !(m.d.attacks && m.d.carrier == Some(0)) {
        let seed = m.d.rng.bits();
        m.d.reset(seed, &m.world);
    }
    let first = m.d.purse.money;
    let spot = m.d.field().goals[0].spots[0];
    (m.d.phase, m.d.time, m.d.feet) = (Phase::Plays, 0.0, spot);
    for a in &mut m.d.actors {
        (a.came, a.alive) = (true, true);
    }
    assert!(m.d.may_plant());
    let world = &m.world;
    for _ in 0..(PLANT * 0.9 / STEP) as i32 {
        m.d.plant();
        m.d.tick(STEP, world);
    }
    assert!(m.d.charge().is_none() && m.d.planting().unwrap().1 > 3.0);
    // letting go loses it all
    m.d.tick(STEP, world);
    assert!(m.d.planting().is_none());
    let mut other = Rounds::new(m.d.field.clone(), m.d.ways.clone());
    std::mem::swap(&mut other, &mut m.d);
    let mut d = other;
    for _ in 0..(PLANT * 1.1 / STEP) as i32 {
        d.plant();
        d.tick(STEP, world);
    }
    assert!(d.charge().is_some_and(|s| s.ours()) && d.phase() == Phase::Planted);
    assert_eq!(d.purse.money, first + money::PLANTED);
    assert_eq!(d.fighter(0).plants, 1);
    // the same one, had the player fallen before
    m.d.attacks = true;
    (m.d.phase, m.d.carrier, m.d.feet) = (Phase::Plays, Some(0), spot);
    m.d.player_died();
    assert!(m.d.carrier().is_none() && m.d.dropped() == Some(spot));
    m.d.actors[1].feet = spot;
    (m.d.actors[1].came, m.d.actors[1].alive) = (true, true);
    m.d.carry();
    assert_eq!(m.d.carrier(), Some(2));
}

#[test]
fn money_comes_and_goes() {
    let mut p = Purse::with(3000);
    p.open();
    let gun = crate::weapons::stats::weapons_of("SMGs")[0];
    assert_eq!(p.buy(gun.name), Deal::Bought);
    assert_eq!(p.money, 3000 - gun.price);
    // another one gives the money of the first one back
    let other = crate::weapons::stats::weapons_of("Shotguns")[0];
    assert_eq!(p.buy(other.name), Deal::Bought);
    assert_eq!(p.money, 3000 - other.price);
    assert_eq!(p.buy(other.name), Deal::Returned);
    assert_eq!((p.money, p.kit.weapons[0].as_str()), (3000, ""));
    assert_eq!(p.buy_shield(money::FULL), Deal::Bought);
    assert_eq!(p.buy_shield(money::LIGHT), Deal::Bought);
    assert_eq!((p.money, p.kit.shield), (2600, 25.0));
    p.open();
    assert_eq!(p.buy_shield(money::LIGHT), Deal::Has);
    p.money = 100;
    assert!(matches!(p.buy(gun.name), Deal::Missing(_)));
    p.earn(50_000);
    assert_eq!(p.money, money::MOST);
    assert!(money::for_loss(5) > money::for_loss(0) && money::for_loss(5) < money::WON + 1);
}

#[test]
fn bots_buy_what_they_can_pay() {
    let mut rng = Random::new(3);
    for start in [800, 2000, 3000, 4500, 9000] {
        for _ in 0..50 {
            let mut left = start;
            let (gun, shield) = money::shop(&mut left, money::free_gun(), 0.0, true, &mut rng);
            assert!(left >= 0 && left <= start);
            let spent = start - left;
            assert!(spent >= money::price_of(gun.name()));
            if start >= 4500 {
                assert!(money::price_of(gun.name()) >= 2000 && shield > 0.0);
            }
        }
    }
}

#[test]
fn a_file_beside_the_map_names_goals() {
    let said =
        field::Said::read("attack 1 2 3 0.5\ngoal A 0 0 0 -8 6 1\nnonsense\ndefend 4 5 6 x\n");
    assert_eq!(said.attack.unwrap().feet, vec3(1.0, 2.0, 3.0));
    assert_eq!(
        said.goals,
        vec![("A".into(), vec3(-8.0, 0.0, 0.0), vec3(0.0, 6.0, 1.0))]
    );
    assert!(said.defend.is_none());
}

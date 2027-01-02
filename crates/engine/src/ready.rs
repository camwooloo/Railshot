//! Scripts that come with the engine, for what most games need. They work by name like a project's own,
//! and a file with the same name in the project's `scripts` folder takes their place.

pub struct Ready {
    pub name: &'static str,
    pub source: &'static str,
}

macro_rules! ready {
    ($($name:literal),*) => { &[$(Ready { name: $name, source: include_str!(concat!("ready/", $name, ".luau")) }),*] };
}

pub const ALL: &[Ready] = ready!(
    "rules",
    "coin",
    "heart",
    "key",
    "door",
    "spring",
    "mover",
    "spinner",
    "crumble",
    "checkpoint",
    "goal",
    "hazard",
    "foe",
    "talk",
    "spell",
    "topple",
    "enemy",
    "hero",
    "gun",
    "target"
);

impl Ready {
    /// The comment at the top of the script: what it does and its settings.
    pub fn about(&self) -> String {
        self.source
            .lines()
            .map_while(|l| l.strip_prefix("-- "))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

pub fn find(name: &str) -> Option<&'static Ready> {
    ALL.iter().find(|r| r.name == name)
}

#[cfg(test)]
mod tests {
    use crate::assets::Library;
    use crate::play::Play;
    use crate::player::Input;
    use crate::scene::{Object, PlayerKind, Scene, Shape};
    use crate::world::World;
    use glam::{Vec2, Vec3};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::rc::Rc;

    #[test]
    fn all_are_explained_and_can_be_read() {
        for r in super::ALL {
            assert!(r.about().len() > 30, "{}", r.name);
            crate::script::check(r.name, r.source).unwrap();
        }
    }

    /// A field with walls, somebody at each place, and the player at the start. With `hero` the player can hit back.
    fn field(
        walls: &[([f32; 3], [f32; 3])],
        people: &[([f32; 3], f32, Value)],
        hero: bool,
    ) -> Play {
        let mut library = Library::default();
        let who = "kit/person/1";
        library.need(Path::new("none"), who).unwrap();
        let size = library.models[0].1.size.to_array();
        let mut s = Scene {
            scripts: vec!["rules".into()],
            ..Default::default()
        };
        s.player.kind = PlayerKind::ThirdPerson;
        s.add(Object {
            name: "Ground".into(),
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        for (position, size) in walls {
            s.add(Object {
                name: "Wall".into(),
                position: *position,
                size: *size,
                ..Default::default()
            });
        }
        for (i, (at, yaw, data)) in people.iter().enumerate() {
            s.add(Object {
                name: format!("Enemy {}", i + 1),
                shape: Shape::Model,
                model: Some(who.into()),
                size,
                position: [at[0], at[1] + size[1] * 0.5, at[2]],
                rotation: [0.0, *yaw, 0.0],
                script: Some("enemy".into()),
                data: serde_json::from_value(data.clone()).unwrap(),
                ..Default::default()
            });
        }
        if hero {
            s.add(Object {
                name: "Hero".into(),
                shape: Shape::None,
                solid: false,
                script: Some("hero".into()),
                ..Default::default()
            });
        }
        Play::new(&s, Rc::new(library), Path::new("no-scripts"))
    }
    fn go(p: &mut Play, seconds: f32, input: Input) {
        (0..(seconds * 120.0) as usize).for_each(|_| p.update(1.0 / 119.9, input));
        assert_eq!(p.game().log.errors, 0, "{:?}", p.game().log.lines);
    }
    fn ask(p: &mut Play, code: &str) -> Value {
        p.run(&format!("return {code}")).unwrap()
    }
    fn state(p: &mut Play, i: usize) -> String {
        ask(
            p,
            &format!(
                "(function() local e = find('Enemy {i}') return e and e.data.state or 'gone' end)()"
            ),
        )
        .as_str()
        .unwrap_or("gone")
        .to_string()
    }
    fn hearts(p: &Play) -> String {
        p.game()
            .world
            .menus
            .get("hearts")
            .and_then(|n| n.as_f64())
            .map_or(String::new(), |n| format!("Hearts  {n}"))
    }
    fn feet(p: &Play, i: usize) -> Vec3 {
        let g = p.game();
        let o = g
            .world
            .scene
            .objects
            .iter()
            .find(|o| o.name == format!("Enemy {i}"))
            .unwrap();
        g.world.feet_of(o.id).unwrap()
    }

    #[test]
    fn an_enemy_guards_sees_goes_around_and_hurts() {
        // It looks away at first, and there is a wall in between.
        let mut p = field(
            &[([0.0, 1.5, -5.0], [8.0, 3.0, 0.4])],
            &[([0.0, 0.0, -9.0], 180.0, json!({}))],
            false,
        );
        go(&mut p, 2.0, Input::default());
        assert_eq!(
            (state(&mut p, 1).as_str(), hearts(&p).as_str()),
            ("guard", "Hearts  3")
        );
        p.run("send('noise', {position=player.position, loud=20})")
            .unwrap();
        go(&mut p, 0.5, Input::default());
        assert_eq!(state(&mut p, 1), "look");
        let mut hit = 0.0;
        for i in 0..24 {
            go(&mut p, 0.5, Input::default());
            if hearts(&p) == "Hearts  2" {
                hit = i as f32 * 0.5;
                break;
            }
        }
        assert!(
            hit > 2.0,
            "{} at {:?}, {}",
            state(&mut p, 1),
            feet(&p, 1),
            hearts(&p)
        );
    }

    #[test]
    fn whoever_gets_away_is_searched_and_then_left() {
        let mut p = field(
            &[([0.0, 2.0, -12.0], [60.0, 4.0, 0.4])],
            &[([0.0, 0.0, -8.0], 0.0, json!({}))],
            false,
        );
        go(&mut p, 1.2, Input::default());
        assert_eq!(state(&mut p, 1), "fight");
        p.game_mut().player.place(Vec3::new(0.0, 0.0, -30.0));
        let mut seen = vec![];
        for _ in 0..90 {
            go(&mut p, 0.5, Input::default());
            let s = state(&mut p, 1);
            if seen.last() != Some(&s) {
                seen.push(s)
            }
        }
        assert_eq!(
            seen,
            ["fight", "search", "home", "guard"],
            "{:?}",
            feet(&p, 1)
        );
        assert!(
            feet(&p, 1).distance(Vec3::new(0.0, 0.0, -8.0)) < 1.0,
            "{:?}",
            feet(&p, 1)
        );
    }

    #[test]
    fn a_group_helps_each_other_surrounds_and_takes_turns() {
        // Only the first one looks at the player.
        let four: Vec<_> = (0..4)
            .map(|i| {
                (
                    [i as f32 * 2.5 - 4.0, 0.0, -10.0],
                    if i == 0 { 0.0 } else { 180.0 },
                    json!({}),
                )
            })
            .collect();
        let mut p = field(&[], &four, false);
        go(&mut p, 1.6, Input::default());
        for i in 1..=4 {
            assert_eq!(state(&mut p, i), "fight", "{i}");
        }
        p.run("player.data.safe_until = 999").unwrap();
        go(&mut p, 5.0, Input::default());
        let mut turns = 0.0f64;
        let mut wide = 0.0f32;
        for _ in 0..30 {
            go(&mut p, 0.2, Input::default());
            turns = turns.max(ask(&mut p, "(function() local n = 0 for _, t in player.data.field.turns do if t.till > time() then n += 1 end end return n end)()").as_f64().unwrap());
            let me = p.game().player.feet();
            let mut a: Vec<f32> = (1..=4)
                .map(|i| feet(&p, i) - me)
                .map(|d| d.x.atan2(d.z))
                .collect();
            a.sort_by(f32::total_cmp);
            let gap = (0..4)
                .map(|i| (a[(i + 1) % 4] - a[i]).rem_euclid(std::f32::consts::TAU))
                .fold(0.0, f32::max);
            wide = wide.max(std::f32::consts::TAU - gap);
        }
        assert_eq!(turns, 2.0);
        assert!(wide > 3.3, "they all stand on one side: {wide}");
    }

    /// Prints what a crowd costs: cargo test --release -p railshot crowd -- --ignored --nocapture
    #[test]
    #[ignore]
    fn crowd() {
        let walls: Vec<_> = (0..20)
            .map(|i| {
                (
                    [
                        (i % 5) as f32 * 12.0 - 24.0,
                        1.5,
                        (i / 5) as f32 * 12.0 - 30.0,
                    ],
                    [7.0, 3.0, 0.4],
                )
            })
            .collect();
        for n in [0, 10, 50, 100] {
            let people: Vec<_> = (0..n)
                .map(|i| {
                    (
                        [
                            (i % 10) as f32 * 3.0 - 14.0,
                            0.0,
                            -(i / 10) as f32 * 3.0 - 6.0,
                        ],
                        0.0,
                        {
                            let kind = ["fighter", "caster", "scout", "brute"][i as usize % 4];
                            json!({ "kind": kind })
                        },
                    )
                })
                .collect();
            let mut p = field(&walls, &people, true);
            p.run("player.data.safe_until = 999").unwrap();
            go(&mut p, 3.0, Input::default());
            let began = std::time::Instant::now();
            let mut worst = 0.0f32;
            for _ in 0..1200 {
                let t = std::time::Instant::now();
                go(&mut p, 1.0 / 120.0, Input::default());
                worst = worst.max(t.elapsed().as_secs_f32());
            }
            println!(
                "{n} enemies who fight: {:.3} ms a step, {:.2} ms at worst",
                began.elapsed().as_secs_f32() / 1.2,
                worst * 1000.0
            );
        }
    }

    #[test]
    fn a_caster_throws_and_hides() {
        let mut p = field(
            &[([3.0, 1.5, -11.0], [3.0, 3.0, 0.5])],
            &[([1.0, 0.0, -10.0], 0.0, json!({"kind": "caster"}))],
            false,
        );
        let (mut hidden, mut lowest) = (0, "Hearts  3".to_string());
        for _ in 0..60 {
            go(&mut p, 0.25, Input::default());
            let g = p.game();
            hidden += !g
                .world
                .clear(g.player.feet() + Vec3::Y * 1.6, feet(&p, 1) + Vec3::Y, 0)
                as u32;
            drop(g);
            lowest = lowest.min(hearts(&p));
        }
        assert!(
            hidden > 5 && lowest.as_str() < "Hearts  3",
            "hidden {hidden} of 60 times, {lowest}"
        );
    }

    #[test]
    fn the_player_can_win() {
        let mut p = field(
            &[],
            &[
                ([0.0, 0.0, -9.0], 0.0, json!({"skill": 0})),
                ([2.0, 0.0, -9.0], 0.0, json!({"skill": 0, "kind": "scout"})),
            ],
            true,
        );
        p.run(
            "player.data.safe_until = 999 on('enemies_left', function(n) player.data.left = n end)",
        )
        .unwrap();
        for i in 0..400 {
            // Looks at the nearest and presses the key all the time.
            let near = (1..=2)
                .filter(|i| {
                    p.game()
                        .world
                        .scene
                        .objects
                        .iter()
                        .any(|o| o.name == format!("Enemy {i}"))
                })
                .map(|i| feet(&p, i))
                .min_by(|a, b| a.length().total_cmp(&b.length()));
            let Some(near) = near else { break };
            {
                let mut g = p.game_mut();
                let d = near + Vec3::Y * 0.9 - (g.player.feet() + Vec3::Y * 1.5);
                g.player.turn((-d.x).atan2(-d.z), (d.y / d.length()).asin());
                if i % 3 == 0 {
                    g.world.input.press("mouse1", true);
                }
            }
            go(&mut p, 0.1, Input::default());
        }
        assert_eq!(
            ask(&mut p, "player.data.left").as_f64(),
            Some(0.0),
            "{} {}",
            state(&mut p, 1),
            state(&mut p, 2)
        );
    }

    /// Needs the built-in figure with its animations, so it also tries the blows themselves.
    #[test]
    fn figures_fight_with_their_hands() {
        let mut library = Library::default();
        let who = "kit/anime-heroine/1";
        library.need(Path::new("none"), who).unwrap();
        let size = library.models[0].1.size.to_array();
        let one = |name: &str, z: f32| Object {
            name: name.into(),
            shape: Shape::Model,
            model: Some(who.into()),
            size,
            position: [0.0, size[1] * 0.5, z],
            ..Default::default()
        };
        let mut s = Scene {
            scripts: vec!["rules".into(), "hero".into()],
            ..Default::default()
        };
        s.player.kind = PlayerKind::ThirdPerson;
        s.player.body = Some(s.add(one("Body", 0.0)));
        s.add(Object {
            name: "Ground".into(),
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        s.add(Object {
            script: Some("enemy".into()),
            ..one("Enemy 1", -7.0)
        });
        let mut p = Play::new(&s, Rc::new(library), Path::new("no-scripts"));
        let mut lost = 0.0f32;
        // How low its body comes to lie once it is beaten.
        let mut low = f32::MAX;
        for i in 0..300 {
            if let Some(o) = p
                .game()
                .world
                .scene
                .objects
                .iter()
                .find(|o| o.name == "Enemy 1" && p.game().world.has_fallen(o.id))
            {
                low = low.min(o.position[1]);
            }
            if p.game()
                .world
                .scene
                .objects
                .iter()
                .all(|o| o.name != "Enemy 1")
            {
                break;
            }
            lost = lost.max(
                3.0 - hearts(&p)
                    .trim_start_matches("Hearts ")
                    .trim()
                    .parse::<f32>()
                    .unwrap_or(3.0),
            );
            // Lets it come, takes one blow, and then strikes back.
            if lost > 0.0 && i % 4 == 0 {
                let b = &mut p.game_mut().world.input;
                b.press("mouse1", true);
                b.press("mouse1", false);
            }
            go(&mut p, 0.1, Input::default());
        }
        assert!(lost > 0.0, "{} {:?}", state(&mut p, 1), feet(&p, 1));
        assert!((-0.1..size[1] * 0.35).contains(&low), "it lies at {low}");
        assert_eq!(
            ask(&mut p, "player.data.field.left").as_f64(),
            Some(0.0),
            "{}",
            state(&mut p, 1)
        );
    }

    /// Whoever falls is no wall to those who look for a way: not while they lie there, and not when they are gone.
    #[test]
    fn the_fallen_stand_in_nobodys_way() {
        for walks in [true, false] {
            let mut library = Library::default();
            let who = "kit/anime-heroine/1";
            library.need(Path::new("none"), who).unwrap();
            let size = library.models[0].1.size.to_array();
            let mut s = Scene::default();
            s.player.kind = PlayerKind::None;
            s.add(Object {
                name: "Ground".into(),
                position: [0.0, -0.5, 0.0],
                size: [80.0, 1.0, 80.0],
                ..Default::default()
            });
            let id = s.add(Object {
                shape: Shape::Model,
                model: Some(who.into()),
                size,
                position: [0.0, size[1] * 0.5, 0.0],
                ..Default::default()
            });
            let mut w = World::new(&s, Rc::new(library));
            let room = crate::nav::Room {
                radius: 0.3,
                height: 1.75,
            };
            let (from, to) = (Vec3::new(-4.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0));
            let long = |w: &mut World| w.find_way(room, from, to).length(from);
            w.physics_step();
            if walks {
                w.walker(id);
            }
            w.physics_step();
            assert_eq!(long(&mut w) < 8.01, walks, "{}", long(&mut w));
            w.fall(id, Vec3::new(1.0, 1.0, 0.0)).unwrap();
            w.physics_step();
            assert!(long(&mut w) < 8.01, "just fallen: {}", long(&mut w));
            for _ in 0..240 {
                w.begin_step();
                w.physics_step();
            }
            assert!(long(&mut w) < 8.01, "lying: {}", long(&mut w));
            w.destroy(id);
            w.bury();
            w.physics_step();
            assert!(long(&mut w) < 8.01, "gone: {}", long(&mut w));
        }
    }

    /// Whoever stands at the goal already when the last enemy falls has won too.
    #[test]
    fn the_goal_waits_for_the_last_enemy() {
        let mut p = field(&[], &[([0.0, 0.0, -20.0], 0.0, json!({"sees": 1}))], false);
        p.run("spawn{ name = 'Goal', shape = 'none', solid = false, position = player.position, size = vec(2, 2, 2), script = 'goal', data = { needs_all = true } }").unwrap();
        go(&mut p, 1.0, Input::default());
        assert!(!p.game().world.menus.get("finished").is_some_and(|t| t != 0));
        p.run("send('hit', {object=find('Enemy 1').id, damage=999, by='player'})")
            .unwrap();
        go(&mut p, 0.5, Input::default());
        assert!(
            p.game().world.menus.get("finished").is_some_and(|t| t != 0),
            "{:?}",
            p.game().log.lines
        );
    }

    #[test]
    fn a_fight_can_be_saved() {
        let people = [
            ([0.0, 0.0, -7.0], 0.0, json!({})),
            ([2.0, 0.0, -7.0], 0.0, json!({"kind": "caster"})),
            ([-2.0, 0.0, -7.0], 0.0, json!({})),
        ];
        let mut p = field(&[], &people, false);
        let scene = p.game().world.scene.clone();
        go(&mut p, 3.0, Input::default());
        p.run("player.data.safe_until = 999 send('hit', {object=find('Enemy 1').id, damage=20, by='player'}) send('hit', {object=find('Enemy 3').id, damage=999, by='player'})").unwrap();
        go(&mut p, 0.1, Input::default());
        let (kept, was) = (
            p.snapshot(&scene),
            ask(
                &mut p,
                "{find('Enemy 1').data.left, player.data.field.left}",
            ),
        );
        let mut p = Play::new(
            &scene,
            p.game().world.library.clone(),
            Path::new("no-scripts"),
        );
        p.restore(&kept, &scene, None);
        go(&mut p, 0.1, Input::default());
        assert_eq!(
            ask(
                &mut p,
                "{find('Enemy 1').data.left, player.data.field.left}"
            ),
            was
        );
        assert_eq!(
            (was[0].as_f64(), was[1].as_f64(), state(&mut p, 3).as_str()),
            (Some(40.0), Some(2.0), "gone")
        );
        go(&mut p, 5.0, Input::default());
        assert_eq!(
            (state(&mut p, 1).as_str(), state(&mut p, 2).as_str()),
            ("fight", "fight")
        );
        // No lights and marks are left over from before.
        let n = p
            .game()
            .world
            .scene
            .objects
            .iter()
            .filter(|o| o.name == "Mark" || o.name == "Bolt")
            .count();
        assert!(n <= 3, "{n}");
    }

    #[test]
    fn a_friend_comes_along_and_fights() {
        let mut p = field(
            &[],
            &[
                (
                    [2.0, 0.0, 2.0],
                    0.0,
                    json!({"team": "player", "health": 300}),
                ),
                ([0.0, 0.0, -24.0], 0.0, json!({})),
            ],
            false,
        );
        go(
            &mut p,
            3.0,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        assert!(
            feet(&p, 1).distance(p.game().player.feet()) < 7.0,
            "{:?}",
            feet(&p, 1)
        );
        p.run("player.data.safe_until = 999").unwrap();
        go(&mut p, 20.0, Input::default());
        assert_eq!(
            ask(&mut p, "player.data.field.left").as_f64(),
            Some(0.0),
            "{} {:?}",
            state(&mut p, 1),
            feet(&p, 1)
        );
    }
}

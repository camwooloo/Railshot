use super::draw::{LAYOUTS, Mirror};
use super::*;
use crate::play::Play;
use crate::player::Input;
use std::path::Path;
use std::rc::Rc;

fn drawing(rows: &str, heights: &str) -> Result<Drawing, String> {
    Drawing::after(None, &json!({ "op": "plan", "rows": rows, "heights": heights })).map(|d| d.0)
}

/// One change after another, as they arrive from outside.
fn made(scene: &mut Scene, library: &mut Library, op: Value) -> Result<Value, String> {
    for m in models_of(scene, &op) {
        library.need(Path::new("none"), &m)?;
    }
    change(scene, &op, library)
}

fn pieces(s: &Scene) -> Vec<&Object> {
    s.objects.iter().filter(|o| o.data.get(MARK).is_some_and(Value::is_string)).collect()
}

#[test]
fn a_plan_knows_its_ways_and_views() {
    let p = Plan::of(&drawing("#########\n#TT..A..#\n#.###.#.#\n#.#...D.#\n#.#.#.#.#\n#SS...D.#\n#########", "").unwrap()).0;
    let r = json!(p.report().0);
    assert_eq!(r["goals"][0]["goal"], "A");
    let time = |k: &str| r["goals"][0][k].as_f64().unwrap();
    assert!((time("defenders_seconds") - 3.0 * 4.0 / 5.4).abs() < 0.1, "{r}");
    assert!(time("attackers_seconds") > time("defenders_seconds"), "{r}");
    assert_eq!(r["longest_view"]["metres"], 24.0, "{r}");
}

#[test]
fn stairs_join_heights_and_walls_part_them() {
    let wrong = |rows, heights| Plan::of(&drawing(rows, heights).unwrap()).1;
    assert!(wrong("#####\n#S^A#\n#...#\n#####", "00000\n00020\n00000\n00000")[0].words.contains("open ground ahead and behind"));
    assert!(wrong("#####\n#S>A#\n#...#\n#####", "")[0].words.contains("rise from 0 to 0"));
    let d = drawing("#####\n#S>A#\n#...#\n#####", "00000\n00020\n00000\n00000").unwrap();
    let (p, wrong) = Plan::of(&d);
    assert!(wrong.is_empty());
    let far = p.seconds(&p.all_of('S'), false);
    assert!((far[8] - 2.0 * 4.0 / 5.4).abs() < 0.01, "up the stairs: {far:?}");
    assert!(!p.goes(ivec2(3, 2), ivec2(0, -1)) && p.goes(ivec2(3, 1), ivec2(0, 1)), "only down from the side");
    assert!(drawing("####\n#??#\n####", "").is_err());
}

#[test]
fn strokes_paint_what_they_say() {
    let d = drawing(&["########"; 8].join("\n"), "").unwrap();
    let paint = |d: &Drawing, all: Value| Drawing::after(Some(d), &json!({ "paint": all })).map(|d| d.0);
    let rows = |d: &Drawing| d.write()["rows"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect::<Vec<_>>();
    let d = paint(&d, json!([{ "kind": ".", "from": [1, 1], "to": [3, 3] }, { "kind": ".", "along": [[2, 3], [2, 6], [6, 6]] }, { "kind": "D", "at": [2, 4] }, { "rows": ["S X"], "at": [1, 1] }])).unwrap();
    assert_eq!(rows(&d), ["########", "#S.X####", "#...D..#", "#...##.#", "######.#", "######.#", "######.#", "########"]);
    // Raise a yard, and stairs find their own way up.
    let up = paint(&d, json!([{ "height": 2, "fill": [5, 6] }, { "height": 0, "from": [2, 5], "to": [3, 6] }, { "kind": "/", "at": [3, 6] }])).unwrap();
    assert!(rows(&up)[3] == "#...##v#" && Plan::of(&up).1.is_empty(), "{:?}", Plan::of(&up).1);
    // New ground goes on at the height that is beside it.
    let on = paint(&up, json!([{ "kind": ".", "at": [6, 5] }])).unwrap();
    assert_eq!(on.level(ivec2(5, 6)), 2);
    let m = Drawing::after(Some(&d), &json!({ "mirror": "turn" })).unwrap().0;
    assert!(rows(&m)[6] == "####X.T#" && rows(&m)[1] == "#S.X####", "{:?}", rows(&m));
    let both = paint(&d, json!([{ "kind": "<", "at": [5, 2], "mirror": "sides" }])).unwrap();
    assert!(both.kind(ivec2(2, 5)) == '<' && both.kind(ivec2(5, 5)) == '>');
    let wider = Drawing::after(Some(&d), &json!({ "size": { "places": 12, "rows": 10 } })).unwrap().0;
    assert_eq!((wider.wide, wider.high, wider.kind(ivec2(3, 2))), (12, 10, 'S'));
    for wrong in [json!([{ "kind": "?", "at": [1, 1] }]), json!([{ "kind": ".", "at": [1, 99] }]), json!([{ "kind": ".", "from": [0, 0], "to": [2_000_000_000, 2_000_000_000] }]), json!([{ "at": [1, 1] }]), json!("x")] {
        assert!(paint(&d, wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn only_what_differs_is_built_anew() {
    let (mut library, mut scene) = (Library::default(), Scene::default());
    let mine = scene.add(Object { name: "Mine".into(), ..Default::default() });
    let rows = "#########\n#S.X..=T#\n#.......#\n####D####\n###.A.###\n#########";
    let done = made(&mut scene, &mut library, json!({ "op": "plan", "rows": rows })).unwrap();
    assert!(pieces(&scene).len() > 20, "{done}");
    let was = scene.objects.clone();
    assert_eq!(made(&mut scene, &mut library, json!({ "op": "plan", "rows": rows })).unwrap()["built_anew"], 0);
    assert_eq!(scene.objects.len(), was.len());
    // One object moved by hand, one thrown away, one copied.
    let crates: Vec<u32> = scene.objects.iter().filter(|o| o.name.starts_with("tac-crate")).map(|o| o.id).collect();
    assert_eq!(crates.len(), 2);
    scene.get_mut(crates[0]).unwrap().position[0] += 0.7;
    let moved = scene.get(crates[0]).unwrap().position;
    scene.objects.retain(|o| o.id != crates[1]);
    let copy = scene.get(crates[0]).unwrap().clone();
    let copy = scene.add(copy);
    let was: Vec<u32> = pieces(&scene).iter().map(|o| o.id).collect();
    let done = made(&mut scene, &mut library, json!({ "op": "plan", "paint": [{ "kind": "o", "at": [2, 6] }] })).unwrap();
    assert!(done["built_anew"].as_u64().unwrap() < 4, "{done}");
    // Besides the column itself, what hung above the free ground there may have gone.
    let gone = was.iter().filter(|id| scene.get(**id).is_none()).count();
    assert!(gone < 4, "{gone} of {}", was.len());
    assert!(scene.get(crates[0]).unwrap().position == moved && scene.get(crates[1]).is_none() && scene.get(mine).is_some());
    // The crate's place becomes plain ground: the plan's own crate goes, the copy stays.
    made(&mut scene, &mut library, json!({ "op": "plan", "paint": [{ "kind": ".", "at": [1, 3] }] })).unwrap();
    assert!(scene.get(crates[0]).is_none() && scene.get(copy).is_some());
    let fresh = made(&mut scene, &mut library, json!({ "op": "plan", "fresh": true })).unwrap();
    assert!(fresh["built_anew"].as_u64().unwrap() > 20, "{fresh}");
    let read = made(&mut scene, &mut library, json!({ "op": "plan" })).unwrap();
    assert_eq!((&read["numbers"], &read["plan"]["rows"][2]), (&fresh["numbers"], &json!("#.....o.#")));
    made(&mut scene, &mut library, json!({ "op": "plan", "remove": true })).unwrap();
    assert!(pieces(&scene).is_empty() && known(&scene).is_none() && scene.get(mine).is_some());
}

/// Plans from before there was a page for them had another way to mark their objects.
#[test]
fn older_plans_are_taken_over() {
    let (mut library, mut scene) = (Library::default(), Scene::default());
    let old = |v: Value| Object { data: [(MARK.to_string(), v)].into_iter().collect(), ..Default::default() };
    scene.add(old(json!(true)));
    scene.add(old(json!({ "rows": ["#####", "#S.T#", "#####"], "heights": [], "seed": 4, "colours": [2] })));
    made(&mut scene, &mut library, json!({ "op": "plan", "paint": [{ "kind": "x", "at": [1, 2] }] })).unwrap();
    let d = known(&scene).unwrap();
    assert_eq!((d.seed, d.colours.as_slice(), d.place.as_str(), d.kind(ivec2(2, 1))), (4, &[2][..], "harbour", 'x'));
    assert!(pieces(&scene).len() > 10 && scene.objects.iter().all(|o| o.data.get(MARK) != Some(&json!(true))));
}

#[test]
fn every_layout_can_be_played_to_its_end() {
    for (name, ..) in LAYOUTS {
        for seed in 1..=8 {
            for (w, h) in [(16, 14), (24, 20), (40, 33)] {
                if w == 40 && seed > 3 {
                    continue;
                }
                let d = Drawing::layout(name, seed, w, h).unwrap();
                let (p, wrong) = Plan::of(&d);
                let (numbers, notes) = p.report();
                let picture = d.write()["rows"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect::<Vec<_>>().join("\n");
                assert!(wrong.is_empty() && notes.is_empty(), "{name} {seed} {w}x{h}: {wrong:?} {notes:?}\n{picture}");
                if name == "arena" {
                    assert!(p.all().filter(|c| p.open(*c)).count() as f32 > w as f32 * h as f32 * 0.45, "{name} {seed}\n{picture}");
                }
                if matches!(name, "rooms" | "maze") {
                    assert!(numbers["seconds_to_the_finish"].as_f64().unwrap() > 3.0, "{name} {seed}\n{picture}");
                }
                if std::env::var("SHOW").is_ok_and(|s| s == name) && seed < 3 {
                    println!("{name} {seed}\n{picture}\n{}", json!(numbers));
                }
            }
        }
    }
}

#[test]
fn an_arena_is_fair() {
    let d = Drawing::layout("arena", 3, 24, 20).unwrap();
    let mut m = d.clone();
    m.mirror(Mirror::Turn);
    assert!(d.kinds == m.kinds && d.levels == m.levels, "both halves are the same: {:#} {:#}", d.write(), m.write());
}

/// Somebody walks through each kind of opening and up each kind of stairs, in every place.
#[test]
fn every_place_can_be_walked() {
    for l in build::places() {
        for block in l.models() {
            assert!(crate::kit::find(block.strip_prefix(crate::kit::PREFIX).unwrap().split('/').next().unwrap()).is_some());
        }
        for (way, rise) in [('D', 0), ('G', 0), ('^', 1), ('^', 2)] {
            let (mut library, mut scene) = (Library::default(), Scene { objects: vec![], ..Default::default() });
            let (side, top) = if rise == 0 { ("#", "0") } else { (".", if rise == 1 { "1" } else { "2" }) };
            let rows = format!("#####\n#...#\n#...#\n#{side}{way}{side}#\n#...#\n#.S.#\n#####");
            let up = format!("0{top}{top}{top}0");
            let heights = format!("00000\n{up}\n{up}\n00000\n00000\n00000\n00000");
            made(&mut scene, &mut library, json!({ "op": "plan", "rows": rows, "heights": heights, "place": l.name })).unwrap();
            scene.player.kind = crate::scene::PlayerKind::ThirdPerson;
            scene.check().unwrap();
            let mut p = Play::new(&scene, Rc::new(library), Path::new("no-scripts"));
            for _ in 0..120 * 5 {
                p.update(1.0 / 120.0, Input { walk: glam::Vec2::Y, ..Default::default() });
            }
            let feet = p.game().player.feet();
            assert!(feet.z < -5.0 && (feet.y - rise as f32).abs() < 0.3, "{} {way} {rise}: stopped at {feet}", l.name);
        }
    }
}

/// How long a stroke takes on a large map: `cargo test --profile fast -p railshot a_stroke_costs -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_stroke_costs() {
    for (name, ..) in LAYOUTS {
        let now = std::time::Instant::now();
        Drawing::layout(name, 2, 40, 33).unwrap();
        println!("the layout {name}: {:?}", now.elapsed());
    }
    for (place, wide, high) in [("harbour", 32, 30), ("forest", 32, 30), ("dungeon", 64, 64)] {
        let (mut library, mut scene) = (Library::default(), Scene::default());
        let now = std::time::Instant::now();
        made(&mut scene, &mut library, json!({ "op": "plan", "layout": "rooms", "place": place, "size": { "places": wide, "rows": high } })).unwrap();
        let first = now.elapsed();
        let (old, mut new) = (known(&scene).unwrap(), known(&scene).unwrap());
        new.set(&[ivec2(8, 8)], Some('x'), None, Mirror::None);
        let mut op = new.write();
        op["op"] = json!("plan");
        models_of(&scene, &op).iter().for_each(|m| drop(library.need(Path::new("none"), m).unwrap()));
        let now = std::time::Instant::now();
        rebuild(&mut scene, Some(&old), &new, &library).unwrap();
        let stroke = now.elapsed();
        let now = std::time::Instant::now();
        let p = Plan::of(&new).0;
        p.report();
        println!("{place}: {} objects, first {first:?}, a stroke {stroke:?}, numbers {:?}", scene.objects.len(), now.elapsed());
    }
}

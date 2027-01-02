//! For looking at motions without the engine: MOTIONS=recipes.txt MOTIONS_OUT=folder cargo test -p railshot motions_to_look_at
//! writes each recipe fitted to the anime figure, for tools/motion/watch.py.

use super::*;

#[test]
fn motions_to_look_at() {
    let (Ok(from), Ok(to)) = (std::env::var("MOTIONS"), std::env::var("MOTIONS_OUT")) else { return };
    let body = read::body();
    let figure = crate::character::Character::read(r#"{}"#).unwrap().make().unwrap();
    let rig = figure.rig.unwrap();
    let fit = fit::Fit::new(body, &rig).unwrap();
    let write = |name: &str, c: &crate::rig::Clip| {
        let n = rig.bones.len();
        let all: Vec<Vec<[f32; 7]>> = c.places.chunks(n).map(|p| rig.globals(p).iter().map(|m| {
            let (_, q, t) = m.to_scale_rotation_translation();
            [t.x, t.y + rig.height * 0.5, t.z, q.x, q.y, q.z, q.w]
        }).collect()).collect();
        let bones: Vec<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
        std::fs::write(format!("{to}/{name}.json"), serde_json::json!({ "seconds": c.seconds, "bones": bones, "poses": all }).to_string()).unwrap();
    };
    // Each line of the file: a name for it, a space, and its recipe.
    for l in std::fs::read_to_string(from).unwrap().lines().filter(|l| !l.is_empty()) {
        let (name, recipe) = l.split_once(' ').unwrap();
        let recipe: make::Recipe = serde_json::from_str(recipe).unwrap();
        let find = |n: &str| library::find(n).map(library::clip).ok_or_else(|| format!("no {n}"));
        match recipe.make(&find) {
            Ok(m) => {
                println!("{name}: {:.2} s, {:.2} m/s, path to {:?}", m.clip.seconds, m.clip.speed * 1.17, m.path.last());
                println!("  left foot down at {:?}, right at {:?}", make::landings(&m.clip, true), make::landings(&m.clip, false));
                let gone: Vec<String> = m.path.windows(2).step_by(6).map(|w| format!("{:.1}", w[0].truncate().distance(w[1].truncate()) * crate::rig::RATE * 1.17)).collect();
                println!("  metres a second, five times a second: {}", gone.join(" "));
                write(name, &fit.clip(&m.clip, m.manner));
            }
            Err(e) => panic!("{name}: {e}"),
        }
    }
    write("rest", &crate::rig::Clip { name: "rest".into(), seconds: 0.1, speed: 0.0, places: [rig.rest.clone(), rig.rest.clone()].concat() });
    for c in &rig.clips {
        write(&format!("own-{}", c.name), c);
    }
}

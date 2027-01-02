//! Reads every animation of a packaged game: `--example movements -- GAME USMAP VERSION [NAME]`. With a name it shows some of that one.
use railshot_unreal::{package::Version, project::Project, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("say a version such as 5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let (mut good, mut keys, mut skeletons, mut added) = (0, 0, BTreeMap::new(), 0);
    let mut why: BTreeMap<String, (usize, String)> = BTreeMap::new();
    // Turns have to be whole, and nothing jumps within one picture of an animation that was read well.
    let (mut off, mut jumps) = (0.0f64, vec![]);
    for path in g.packages() {
        let Ok(p) = g.package(&path) else { continue };
        for at in 0..p.exports.len() {
            if p.class(&p.exports[at]) != "AnimSequence" || args.get(3).is_some_and(|n| *n != p.exports[at].name) {
                continue;
            }
            let mut one = || -> Result<(), String> {
                let about = g.about_movement(&p, at)?;
                let s = about.skeleton.clone().ok_or("it has no skeleton")?;
                if !skeletons.contains_key(&s) {
                    let p = g.package(&s.path)?;
                    skeletons.insert(s.clone(), g.skeleton(&p, s.at)?);
                }
                let m = g.movement(&p, at, &skeletons[&s])?;
                added += about.added as usize;
                let mut most = (0.0f64, 0);
                for t in &m.tracks {
                    keys += t.at.len() + t.turn.len() + t.scale.len();
                    for q in &t.turn {
                        off = off.max((q.iter().map(|v| v * v).sum::<f64>().sqrt() - 1.0).abs());
                    }
                    for w in t.turn.windows(2) {
                        let d = w[0].iter().zip(&w[1]).map(|(a, b)| a * b).sum::<f64>().abs().min(1.0).acos().to_degrees() * 2.0;
                        most = if d > most.0 { (d, t.bone) } else { most };
                    }
                }
                let far = m.tracks.iter().flat_map(|t| &t.at).flatten().fold(0.0f64, |a, v| a.max(v.abs()));
                jumps.push((most.0, far, format!("{} {:?} {:.2} s, {} pictures", m.name, skeletons[&s].bones.get(most.1).map(|b| &b.name), m.seconds, m.frames)));
                if args.len() > 3 {
                    for t in m.tracks.iter().take(8) {
                        let b = &skeletons[&s].bones[t.bone];
                        println!("{} ({:?}) rest {:.2?} {:.3?}\n   at {} {:.2?}\n   turn {} {:.3?}\n   size {:?}", b.name, skeletons[&s].fits[t.bone], b.at, b.turn, t.at.len(), t.at.first(), t.turn.len(), t.turn.first(), t.scale.first());
                    }
                }
                Ok(())
            };
            match one() {
                Ok(()) => good += 1,
                Err(e) => {
                    let w = why.entry(e).or_default();
                    (w.0, w.1) = (w.0 + 1, path.clone());
                }
            }
        }
    }
    println!("{good} animations read, {added} of them are added to others, {} skeletons, {keys} keys, turns are off by {off:.5}", skeletons.len());
    jumps.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, far, w) in jumps.iter().take(8) {
        println!("{d:.1} degrees in one picture, {far:.0} cm: {w}");
    }
    for (m, (n, at)) in why.into_iter().take(12) {
        println!("{n} x {m} ({at})");
    }
    Ok(())
}

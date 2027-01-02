//! Reads every sound of a packaged game: `--example sounds -- GAME USMAP VERSION [FOLDER]`. With a folder it also writes them there, packed and unpacked.
use railshot_unreal::{package::Version, project::Project, sound::Sound, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("say a version such as 5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let (mut kinds, mut why) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, (usize, String)>::new());
    let mut n = 0;
    for path in g.packages() {
        let Ok(p) = g.package(&path) else { continue };
        for at in 0..p.exports.len() {
            if p.class(&p.exports[at]) != "SoundWave" {
                continue;
            }
            n += 1;
            let mut one = || -> Result<(), String> {
                let (kind, data) = g.packed_sound(&p, at)?;
                *kinds.entry(kind).or_default() += 1;
                if let Some(to) = args.get(3) {
                    std::fs::write(format!("{to}/{n}.packed"), &data).map_err(|e| e.to_string())?;
                }
                let long = g.sound_length(&p, at)?;
                let s = g.sound(&p, at)?;
                if let Sound::Waves(w) = &s {
                    let has = w.samples.len() as f64 / w.channels as f64 / w.rate as f64;
                    if (has - long).abs() > 0.05 {
                        println!("{path} should take {long:.2} s and takes {has:.2} s");
                    }
                }
                if let Some(to) = args.get(3) {
                    let (ending, file) = s.file();
                    std::fs::write(format!("{to}/{n}.{ending}"), file).map_err(|e| e.to_string())?;
                }
                Ok(())
            };
            if let Err(e) = one() {
                why.entry(e).or_insert((0, path.clone())).0 += 1;
            }
        }
    }
    println!("{n} sounds: {kinds:?}");
    for (e, (n, at)) in why {
        println!("{n} x {e} ({at})");
    }
    Ok(())
}

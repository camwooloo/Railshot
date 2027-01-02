//! Reads every object of a packaged game: `--example objects -- GAME USMAP VERSION [PATH]`. With a path it shows that package.
use railshot_unreal::{archive::Game, package::{Package, Scripts, Version}, usmap::Mappings, value::Objects};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = Game::open(args[0].as_ref(), None)?;
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("5.5")?;
    let version = Version(a.parse().unwrap(), b.parse().unwrap());
    let scripts = Scripts::open(&game, version)?;
    let (mut good, mut bad, mut packages) = (0, 0, 0);
    let mut why: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let all: Vec<String> = game.files().filter(|f| f.ends_with(".uasset") || f.ends_with(".umap")).map(String::from).collect();
    for path in all {
        if args.get(3).is_some_and(|p| !path.ends_with(p.as_str())) {
            continue;
        }
        let p = match Package::open(&game, &path, version, &scripts) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        packages += 1;
        for e in &p.exports {
            let class = p.class(e);
            let mut o = Objects::new(&p, &maps, e)?;
            let got = o.object(class, e);
            if args.len() > 3 {
                println!("{} : {class} (in {}, from {:?} {}) {} bytes, {} left\n    {got:?}", e.name, p.name(e.outer), p.home(e.template), p.name(e.template), e.size, o.r.left());
            }
            match got {
                Ok(_) => good += 1,
                Err(m) => {
                    bad += 1;
                    let w = why.entry(m).or_default();
                    w.0 += 1;
                    w.1 = format!("{path} {}", e.name);
                }
            }
        }
    }
    println!("{packages} packages, {good} objects read, {bad} not");
    let mut why: Vec<_> = why.into_iter().collect();
    why.sort_by_key(|w| std::cmp::Reverse(w.1.0));
    for (m, (n, at)) in why.iter().take(40) {
        println!("{n} x {m} ({at})");
    }
    Ok(())
}

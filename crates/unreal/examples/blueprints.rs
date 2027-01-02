//! Writes the Blueprints and tables of a packaged game as text: `--example blueprints -- GAME USMAP VERSION [PATH]`. With a path it shows that one.
use railshot_unreal::{package::Version, project::Project, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("say a version such as 5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let (mut blueprints, mut functions, mut partly) = (0, 0, 0);
    let mut why: BTreeMap<String, usize> = BTreeMap::new();
    for path in g.packages() {
        if args.get(3).is_some_and(|p| !path.contains(p.as_str())) {
            continue;
        }
        let Ok(p) = g.package(&path) else { continue };
        for at in 0..p.exports.len() {
            if !p.class(&p.exports[at]).ends_with("BlueprintGeneratedClass") {
                continue;
            }
            match g.blueprint(&p, at) {
                Ok((text, n, bad)) => {
                    (blueprints, functions, partly) = (blueprints + 1, functions + n, partly + bad);
                    text.lines().filter(|l| l.contains("can't be read: ")).for_each(|l| *why.entry(l.rsplit("read: ").next().unwrap_or(l).into()).or_default() += 1);
                    if args.len() > 3 {
                        println!("{text}");
                    }
                }
                Err(e) => println!("{path}: {e}"),
            }
        }
        if args.len() > 3 && g.is_data(&p, |m| !railshot_unreal::outline::of_engine(m)) {
            println!("{}", g.data(&p));
        }
    }
    println!("{blueprints} Blueprints with {functions} functions, {partly} only in part: {why:?}");
    Ok(())
}

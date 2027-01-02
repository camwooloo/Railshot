//! Counts the kinds of things in a packaged game: `--example kinds -- GAME USMAP VERSION [KIND]`. With a kind it lists them.
use railshot_unreal::{package::Version, project::Project, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("say a version such as 5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let mut all: BTreeMap<String, usize> = BTreeMap::new();
    for path in g.packages() {
        let Ok(p) = g.package(&path) else { continue };
        for e in p.exports.iter().filter(|e| e.outer == 0) {
            let class = p.class(e);
            *all.entry(class.into()).or_default() += 1;
            if args.get(3).is_some_and(|k| k == class) {
                println!("{path} {} ({} bytes)", e.name, e.size);
            }
        }
    }
    println!("{all:?}");
    Ok(())
}

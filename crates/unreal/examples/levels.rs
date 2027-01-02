//! Reads every level of a packaged game: `--example levels -- GAME USMAP VERSION [PATH]`. With a path it shows that level in full.
use railshot_unreal::{package::Version, project::Project, usmap::Mappings};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    for path in g.levels() {
        if args.get(3).is_some_and(|p| !path.ends_with(p)) {
            continue;
        }
        match g.level(&path) {
            Ok(l) => {
                println!("{path}: {} things, {} lamps, start {:?}, left {:?}, troubles {:?}", l.things.len(), l.lamps.len(), l.start.map(|s| s.at), l.left, l.troubles);
                if args.len() > 3 {
                    for t in &l.things {
                        println!("  {} ({}) {} {:.1?} {:.3?} {:.2?} solid {} visible {} falls {} {} materials", t.name, t.class, t.mesh.path.rsplit('/').next().unwrap(), t.spot.at, t.spot.turn, t.spot.scale, t.solid, t.visible, t.falls, t.materials.len());
                    }
                    for l in &l.lamps {
                        println!("  {l:?}");
                    }
                }
            }
            Err(e) => println!("{path}: {e}"),
        }
    }
    Ok(())
}

//! Makes a usmap from a game's program: `cargo run --release -p railshot-unreal --example usmap -- GAME.exe OUT.usmap [MODULE]`
//! With a module's name it also shows what was declared in there. `?` counts the types of each module.
use railshot_unreal::{exe::Exe, types};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else { return Err("say the program and where the usmap goes".into()) };
    let start = std::time::Instant::now();
    let exe = Exe::new(std::fs::read(&from).map_err(|e| e.to_string())?)?;
    let found = types::find(&exe, &mut |_| Ok(()))?;
    let m = &found.mappings;
    println!("Unreal {:?}: {} types with {} settings, {} lists, {} without a name, in {:.1?}", found.engine, m.structs.len(), m.properties(), m.enums.len(), found.nameless, start.elapsed());
    std::fs::write(&to, m.write()).map_err(|e| e.to_string())?;
    match args.next().as_deref() {
        None => {}
        Some("?") => {
            let mut all: BTreeMap<&str, usize> = BTreeMap::new();
            found.declared.iter().for_each(|d| *all.entry(&d.module).or_default() += 1);
            println!("{all:?}");
            let f: Vec<_> = found.declared.iter().flat_map(|d| &d.functions).collect();
            println!("{} functions, {} without their marks", f.len(), f.iter().filter(|f| f.flags == 0).count());
        }
        Some(module) => found.declared.iter().filter(|d| d.module == module).for_each(|d| println!("{d:?}")),
    }
    Ok(())
}

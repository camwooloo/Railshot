//! Makes a usmap from a game's program: `cargo run --release -p railshot-unreal --example usmap -- GAME.exe OUT.usmap`
use railshot_unreal::{exe::Exe, types};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else { return Err("say the program and where the usmap goes".into()) };
    let start = std::time::Instant::now();
    let exe = Exe::new(std::fs::read(&from).map_err(|e| e.to_string())?)?;
    let found = types::find(&exe, &mut |_| ())?;
    let m = &found.mappings;
    println!("Unreal {:?}: {} types with {} settings, {} lists, {} without a name, in {:.1?}", found.engine, m.structs.len(), m.properties(), m.enums.len(), found.nameless, start.elapsed());
    std::fs::write(&to, m.write()).map_err(|e| e.to_string())
}

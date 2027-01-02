//! Shows what a game's program tells of its own C++: `--example outline -- GAME.exe`
use railshot_unreal::{exe::Exe, outline, types};

fn main() -> Result<(), String> {
    let from = std::env::args().nth(1).ok_or("say the program")?;
    let found = types::find(&Exe::new(std::fs::read(&from).map_err(|e| e.to_string())?)?, &mut |_| Ok(()))?;
    for (m, all) in outline::own(&found.declared) {
        println!("{}", outline::outline(m, &all));
    }
    Ok(())
}

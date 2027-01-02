//! Lists the files of a packaged game, or writes one: `--example files -- GAME.exe [PATH OUT]`
use railshot_unreal::archive::Game;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = Game::open(args.first().ok_or("say the game")?.as_ref(), std::env::var("KEY").ok().as_deref())?;
    for t in &game.troubles {
        eprintln!("{t}");
    }
    if let [_, path, out] = &args[..] {
        return std::fs::write(out, game.read(path)?).map_err(|e| e.to_string());
    }
    if args.get(1).is_some_and(|a| a == "--all") {
        let (mut good, mut bytes) = (0, 0);
        for f in game.files() {
            match game.read(f) {
                Ok(d) => (good, bytes) = (good + 1, bytes + d.len()),
                Err(e) => eprintln!("{f}: {e}"),
            }
        }
        println!("{good} files read, {bytes} bytes");
        return Ok(());
    }
    game.files().for_each(|f| println!("{f}"));
    Ok(())
}

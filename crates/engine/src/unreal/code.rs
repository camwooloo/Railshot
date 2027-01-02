//! What a game does, written out for AI tools to read: its C++ types, its Blueprints, its tables, and where its own source is.
//! It goes into `unreal/GAME/` of the project. Nothing of it runs, and nothing of it goes into an exported game.

use std::path::{Path, PathBuf};

use railshot_unreal::outline;
use railshot_unreal::project::Project;
use railshot_unreal::types::Declared;
use serde::{Deserialize, Serialize};

use super::make::called;
use super::{Names, Progress, file_name};

/// What was written for AI tools.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Code {
    pub game: String,
    /// In the project, such as `unreal/my-game`.
    pub folder: String,
    /// C++ types of the game's own.
    pub types: usize,
    pub blueprints: usize,
    pub functions: usize,
    /// Tables, curves and other files with the game's numbers.
    pub data: usize,
    /// The folder with the C++ that the person wrote, if it was found.
    pub source: Option<PathBuf>,
}

/// More packages than this aren't looked through.
const MOST_PACKAGES: usize = 200_000;
const ABOUT: &str = "about.json";
/// What of a Source folder can be read.
const READABLE: [&str; 6] = ["h", "hpp", "cpp", "inl", "cs", "ini"];
const MOST_LINES: usize = 400;
const MOST_FOUND: usize = 80;

/// The folder with the game's C++, which stands beside its `.uproject`. A packaged game often lies inside its project.
pub fn source_of(from: &Path) -> Option<PathBuf> {
    let from = std::path::absolute(from).ok()?;
    from.ancestors().take(10).find_map(|folder| {
        let source = folder.join("Source");
        let project = || folder.read_dir().is_ok_and(|all| all.flatten().any(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("uproject"))));
        (source.is_dir() && project()).then_some(source)
    })
}

/// Writes everything that can be told. Without the game's files it is the C++ types alone.
pub fn write(root: &Path, game: &str, from: &Path, declared: &[Declared], project: Option<&mut Project>, notes: &mut Vec<String>, progress: &Progress) -> Result<Code, String> {
    let name = file_name(game, "").trim_end_matches('-').to_string();
    let mut code = Code { game: game.into(), folder: format!("unreal/{name}"), source: source_of(from), ..Default::default() };
    let folder = root.join(&code.folder);
    // What was written the last time goes, so that nothing old is taken for the game as it is now.
    if folder.join(ABOUT).is_file() {
        for old in ["cpp", "blueprints", "data"] {
            let _ = std::fs::remove_dir_all(folder.join(old));
        }
    }
    let keep = |part: &str, name: &str, text: &str| -> Result<(), String> {
        let at = folder.join(part).join(name);
        std::fs::create_dir_all(at.parent().unwrap_or(&at)).and_then(|()| std::fs::write(&at, text)).map_err(|e| format!("{} could not be written: {e}", at.display()))
    };

    for (module, all) in outline::own(declared) {
        progress.say(format!("C++ module {module}"), 0.0)?;
        code.types += all.len();
        keep("cpp", &format!("{}.h", crate::surface::tidy_name(module)), &outline::outline(module, &all))?;
    }

    if let Some(g) = project {
        let modules: std::collections::HashSet<String> = outline::own(declared).into_keys().map(String::from).collect();
        let all: Vec<String> = g.packages().into_iter().filter(|p| !p.starts_with("Engine/")).collect();
        if all.len() > MOST_PACKAGES {
            notes.push(format!("The game has {} files, so only the first {MOST_PACKAGES} were looked through for Blueprints and tables", all.len()));
        }
        let (mut names, mut partly, mut left) = (Names::default(), 0, 0);
        for (i, path) in all.iter().take(MOST_PACKAGES).enumerate() {
            if i % 25 == 0 {
                progress.say(format!("File {} of {}, {} Blueprints so far", i + 1, all.len(), code.blueprints), i as f32 / all.len() as f32)?;
            }
            let Ok(p) = g.package(path) else {
                left += 1;
                continue;
            };
            let file = |names: &mut Names| format!("{}.txt", names.of("", &called(path), path));
            let mut some = false;
            for at in 0..p.exports.len() {
                if !p.class(&p.exports[at]).ends_with("BlueprintGeneratedClass") {
                    continue;
                }
                some = true;
                match g.blueprint(&p, at) {
                    Ok((_, 0, _)) if path.ends_with(".umap") => {}
                    Ok((text, functions, bad)) => {
                        code.blueprints += 1;
                        code.functions += functions;
                        partly += bad;
                        keep("blueprints", &file(&mut names), &text)?;
                    }
                    Err(_) => left += 1,
                }
            }
            if !some && g.is_data(&p, |m| modules.contains(m)) {
                code.data += 1;
                keep("data", &file(&mut names), &g.data(&p))?;
            }
        }
        if partly > 0 {
            notes.push(format!("{partly} of {} Blueprint functions could only be read in part. Their files say where", code.functions));
        }
        if left > 0 {
            notes.push(format!("{left} files could not be looked through for Blueprints and tables"));
        }
    }
    about(root, &code)?;
    Ok(code)
}

/// The page that an AI tool reads first, and the list that Railshot finds the folder with.
pub fn about(root: &Path, code: &Code) -> Result<(), String> {
    let folder = root.join(&code.folder);
    let mut t = format!("# {} for Railshot\n\nThis is what the Unreal game does, written out by Railshot, so that the same rules can be written as Luau scripts. Nothing in here runs.\n\n", code.game);
    if let Some(s) = &code.source {
        t += &format!("- **The original C++** is in `{}`. Read that first: it is complete. With Railshot's tools it is `source/`.\n", s.display());
    }
    if code.types > 0 {
        t += &format!("- `cpp/`: {} C++ types of the game's own, with their variables and the functions that Unreal knows, one file for each module. ", code.types);
        t += if code.source.is_some() { "A short overview beside the source.\n" } else { "What the functions do isn't in there: a packaged game only has machine code of it. Work it out from names, from the Blueprints that use them, and by asking the person, and say what you guessed.\n" };
    }
    if code.blueprints > 0 {
        t += &format!("- `blueprints/`: {} Blueprints with their variables, parts, settings and what their functions do.\n", code.blueprints);
    }
    if code.data > 0 {
        t += &format!("- `data/`: {} tables, curves, lists of choices and other files with the game's numbers.\n", code.data);
    }
    t += GUIDE;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{} could not be made: {e}", folder.display()))?;
    std::fs::write(folder.join("README.md"), t).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(ABOUT), serde_json::to_string_pretty(code).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

const GUIDE: &str = "
## How to read the Blueprints

- `EVENT` is where something begins: `ReceiveBeginPlay` when the object appears, `ReceiveTick` in every frame, `BndEvt__...` a button or a touch.
- `L123:` is a place, and `goto L123` goes on there. `if not X goto L123` is an if whose other side comes next.
- `afterwards L123` remembers a place. `end of this path` goes on at the one remembered last, or ends the event. Sequences and loops are made of these.
- Names such as `Add_IntInt_result` are values on their way, without a meaning of their own.
- `Delay(self, 2, ...L123...)` waits, and goes on at that place.
- Under `STARTS WITH` and `PARTS` stands only what differs from the class that it is built on.

## How to convert

1. List what the player does and what the rules are, from the original C++ or the Blueprints. Ask the person about what stays unclear.
2. Look at what Railshot has ready before writing anything: walking, jumping, cameras, enemies, menus, saved games, doors and pickups (`list_scripts`, `script_guide`, `menu_guide`).
3. Write one Luau script for each kind of object that has rules of its own. Don't translate line by line, and leave out what only Unreal needs, such as casts and checks for valid objects.
4. Unreal counts in centimetres with X ahead, Y right and Z up. Railshot counts in metres with Y up. A place (x, y, z) becomes (x, z, y) / 100, and speeds and distances are divided by 100.
5. Variables that are `sent to other players` and functions that run `on the server` belong to games over the internet. Railshot has no such games yet, so write them for one player and tell the person.
6. Widgets become menus with `write_menu`. Numbers from `data/` go into the scripts or into `o.data`.
7. Play each part as soon as it is written, and compare it with the original.
";

/// Every game that was written out in this project.
pub fn all(root: &Path) -> Vec<Code> {
    let Ok(folders) = root.join("unreal").read_dir() else { return vec![] };
    let mut out: Vec<Code> = folders.flatten().filter_map(|f| serde_json::from_str(&std::fs::read_to_string(f.path().join(ABOUT)).ok()?).ok()).collect();
    out.sort_by(|a, b| a.folder.cmp(&b.folder));
    out
}

/// The files of a game with their real places. Those of its source begin with `source/`.
fn files(root: &Path, code: &Code) -> Vec<(String, PathBuf)> {
    fn walk(at: &Path, front: &str, deep: usize, ok: &dyn Fn(&Path) -> bool, out: &mut Vec<(String, PathBuf)>) {
        let Ok(all) = at.read_dir() else { return };
        for f in all.flatten() {
            let (path, name) = (f.path(), format!("{front}{}", f.file_name().to_string_lossy()));
            // Links aren't followed, so that nothing outside the folder can be read.
            match f.file_type() {
                Ok(t) if t.is_dir() && deep < 16 => walk(&path, &format!("{name}/"), deep + 1, ok, out),
                Ok(t) if t.is_file() && ok(&path) => out.push((name, path)),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    if let Some(s) = &code.source {
        walk(s, "source/", 0, &|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| READABLE.iter().any(|r| e.eq_ignore_ascii_case(r))), &mut out);
    }
    walk(&root.join(&code.folder), "", 0, &|p| p.file_name().is_some_and(|n| n != ABOUT), &mut out);
    out.sort();
    out
}

/// For AI tools: the list of files, a part of one, or where some words stand.
pub fn read(root: &Path, game: Option<&str>, file: Option<&str>, find: Option<&str>, from: usize) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let games = all(root);
    let names = || games.iter().map(|g| g.folder.trim_start_matches("unreal/")).collect::<Vec<_>>().join(", ");
    let code = match game {
        Some(n) => games.iter().find(|g| g.game.eq_ignore_ascii_case(n) || g.folder.trim_start_matches("unreal/").eq_ignore_ascii_case(n)).ok_or_else(|| format!("there is no game called {n}. There are: {}", names()))?,
        None if games.len() > 1 => return Err(format!("say which 'game': {}", names())),
        None => games.first().ok_or("no game's code has been written out yet. Use export_unreal_code with the path of the game")?,
    };
    let files = files(root, code);
    let text = |p: &Path| std::fs::read(p).map(|d| String::from_utf8_lossy(&d).into_owned()).map_err(|e| e.to_string());
    if let Some(words) = find.filter(|w| !w.trim().is_empty()) {
        let small = words.to_lowercase();
        let (mut found, mut count) = (vec![], 0);
        for (name, path) in files.iter().filter(|f| file.is_none_or(|n| f.0.starts_with(n))) {
            let Ok(t) = text(path) else { continue };
            for (i, l) in t.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&small)) {
                count += 1;
                if found.len() < MOST_FOUND {
                    found.push(format!("{name}:{}: {}", i + 1, l.trim().chars().take(200).collect::<String>()));
                }
            }
        }
        return Ok(json!({ "found": found, "count": count }));
    }
    let Some(name) = file else {
        let list: Vec<String> = files.iter().take(1500).map(|(n, p)| format!("{n} ({} KB)", p.metadata().map_or(0, |m| m.len().div_ceil(1024)))).collect();
        return Ok(json!({ "game": code, "files": list, "count": files.len(), "next": "Read README.md first, then the files one after another" }));
    };
    let (_, path) = files.iter().find(|f| f.0.eq_ignore_ascii_case(name)).ok_or_else(|| format!("there is no file {name}. Leave 'file' out for the list, or use 'find'"))?;
    let t = text(path)?;
    let lines: Vec<&str> = t.lines().collect();
    let from = from.max(1);
    let part: Vec<String> = lines.iter().skip(from - 1).take(MOST_LINES).map(|l| l.chars().take(2000).collect()).collect();
    let until = from - 1 + part.len();
    let mut out = json!({ "file": name, "text": part.join("\n"), "lines": lines.len() });
    if until < lines.len() {
        out["go_on_from"] = json!(until + 1);
    }
    Ok(out)
}

/// What a person can say to their AI tool.
pub fn wish(root: &Path, code: &Code) -> String {
    let at = std::path::absolute(root.join(&code.folder)).unwrap_or_else(|_| root.join(&code.folder)).display().to_string();
    format!("Convert my Unreal game {} to Railshot. What it does is written out in {at}. Read the README.md there first, with Railshot's tool read_unreal_code or as a file. Tell me what the game does and your plan, then write its rules as Railshot scripts and try them out.", code.game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use railshot_unreal::types::{Form, Setting};

    #[test]
    fn ai_tools_can_read_a_games_code_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("railshot-unreal-code-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let theirs = root.join("theirs/MyGame");
        let (source, program) = (theirs.join("Source/MyGame"), theirs.join("Saved/StagedBuilds/Windows/MyGame.exe"));
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(theirs.join("MyGame.uproject"), "{}").unwrap();
        std::fs::write(source.join("Door.cpp"), "void ADoor::Open()\n{\n    Angle = 90;\n}\n").unwrap();
        std::fs::write(source.join("secret.pem"), "no").unwrap();
        let mine = root.join("mine");
        let door = Declared {
            form: Form::Class,
            name: "ADoor".into(),
            module: "MyGame".into(),
            parent: Some("AActor".into()),
            settings: vec![Setting { name: "Angle".into(), kind: "float".into(), count: 1, flags: 0, notify: None }],
            functions: vec![],
            values: vec![],
        };
        let code = write(&mine, "My Game", &program, &[door], None, &mut vec![], &Progress::default()).unwrap();
        assert_eq!((code.folder.as_str(), code.types, code.source.is_some()), ("unreal/my-game", 1, true));
        let list = read(&mine, None, None, None, 1).unwrap();
        let files = list["files"].to_string();
        assert!(files.contains("source/MyGame/Door.cpp") && files.contains("cpp/") && !files.contains("secret"), "{files}");
        assert!(read(&mine, None, Some("source/MyGame/Door.cpp"), None, 2).unwrap()["text"].as_str().unwrap().starts_with("{\n    Angle"));
        assert_eq!(read(&mine, None, None, Some("angle"), 1).unwrap()["count"], 2);
        assert!(read(&mine, None, Some("../../theirs/MyGame/MyGame.uproject"), None, 1).is_err());
        assert!(read(&mine, Some("another"), None, None, 1).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}

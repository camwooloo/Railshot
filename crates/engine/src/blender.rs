//! New clothes with the Blender that is on this computer: finds it, runs a script in it without a window, and checks what comes out.
//!
//! The scripts are written with `tools/blender/clothes.py`, which is inside this program. They need nothing but Blender itself.

use crate::clothes::{self, ABOUT, Info, MASKS, SCRIPT, SHAPE};
use railshot_front::pc;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const KIT: &[(&str, &str)] = &[("clothes.py", include_str!("../../../tools/blender/clothes.py")), ("body.py", include_str!("../../../tools/blender/body.py"))];
/// Finished scripts to begin with.
pub const EXAMPLES: &[(&str, &str, &str)] = &[
    ("hoodie", "a hooded jumper with a pouch: cloth that falls, sleeves, pockets and seams. Replaces the top", include_str!("../../../tools/blender/examples/hoodie.py")),
    ("shorts", "wide shorts with pockets: legs that fall from a waistband. Replaces the bottom", include_str!("../../../tools/blender/examples/shorts.py")),
    ("beanie", "a knitted hat: a shape without any falling cloth. Replaces what is on the head", include_str!("../../../tools/blender/examples/beanie.py")),
    ("sling-bag", "a small bag on a strap: hard shapes that go over everything else", include_str!("../../../tools/blender/examples/sling_bag.py")),
    ("storm-coat", "a long open coat over a roll-neck: a coloured lining, a hood, belts with buckles, and tails that swing. Replaces the top", include_str!("../../../tools/blender/examples/storm_coat.py")),
    ("quilted-jacket", "a short padded jacket whose colour fades over, with a collar, a zip and ribbons that fly. Replaces the top", include_str!("../../../tools/blender/examples/quilted_jacket.py")),
    ("pleated-skirt", "a skirt with pleats and a long side panel over tights, two belts: it swings. Replaces the bottom", include_str!("../../../tools/blender/examples/pleated_skirt.py")),
    ("long-scarf", "a thick scarf with two long ends that fly behind. Goes over everything else", include_str!("../../../tools/blender/examples/long_scarf.py")),
];
/// Falling cloth takes 10 to 60 seconds on an ordinary computer.
const LONGEST: Duration = Duration::from_secs(360);
const OLDEST: (u32, u32) = (3, 6);
const GET: &str = "Blender is free: get it from https://www.blender.org/download or with: winget install BlenderFoundation.Blender. If it is already on this computer, pass the full path of blender.exe as 'blender', and it is remembered";

/// A script can do all that the person can, so only they decide about it.
const ASK: &str = "The person hasn't allowed AI tools to run scripts in Blender yet. Ask them to switch on 'Let AI make clothes with Blender' in Railshot, under Settings (the gear), and tell them that such a script can open and change everything on this PC that they can. Only they can switch it on: no tool does it, and don't change the setting in another way. Ready clothes work without it: see make_character";

/// Starts a script with our helpers beside it, and turns a mistake into a few lines that say where it is.
const START: &str = r#"import sys, os, runpy
sys.dont_write_bytecode = True
try:
    import numpy
except ImportError:
    print("RAILSHOT: this Blender has no numpy, which the ones from blender.org and Steam bring along"); sys.exit(3)
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
runpy.run_path(os.path.join(here, "make.py"), run_name="__main__")
"#;

/// Where the person's choice of a Blender is remembered, for all projects.
fn note() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::home_dir().map(|h| h.join(".local/share")));
    base.unwrap_or_else(std::env::temp_dir).join("Railshot").join("blender.txt")
}

/// Everywhere a Blender may be, the best first.
fn places() -> Vec<PathBuf> {
    let program = if cfg!(windows) { "blender.exe" } else { "blender" };
    let of = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut all: Vec<PathBuf> = of("RAILSHOT_BLENDER").into_iter().collect();
    all.extend(std::fs::read_to_string(note()).ok().map(|t| PathBuf::from(t.trim())));
    if cfg!(windows) {
        for base in [of("ProgramFiles"), of("ProgramW6432"), of("LOCALAPPDATA").map(|p| p.join("Programs")), of("ProgramFiles(x86)")].into_iter().flatten() {
            all.extend(newest(&base.join("Blender Foundation")).into_iter().map(|f| f.join(program)));
        }
        for steam in [of("ProgramFiles(x86)"), of("ProgramFiles")].into_iter().flatten().map(|p| p.join("Steam")) {
            let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
            all.extend(std::iter::once(steam).chain(libraries(&list)).map(|l| l.join("steamapps/common/Blender").join(program)));
        }
    } else if cfg!(target_os = "macos") {
        all.push("/Applications/Blender.app/Contents/MacOS/Blender".into());
    }
    all.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()).map(|p| p.join(program)));
    if !cfg!(windows) {
        all.push("/snap/bin/blender".into());
    }
    all
}
/// "Blender 5.3" before "Blender 4.10" before "Blender 4.2".
fn newest(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<((u32, u32), PathBuf)> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| (version(&f.file_name().to_string_lossy()).unwrap_or((0, 0)), f.path())).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|a| a.1).collect()
}
/// Steam's folders on other drives.
fn libraries(list: &str) -> Vec<PathBuf> {
    list.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")).map(|p| PathBuf::from(p.trim().trim_matches('"').replace("\\\\", "\\"))).collect()
}
fn version(words: &str) -> Option<(u32, u32)> {
    let at = words.find(|c: char| c.is_ascii_digit())?;
    let mut n = words[at..].split(|c: char| !c.is_ascii_digit()).map(str::parse::<u32>);
    Some((n.next()?.ok()?, n.next()?.ok()?))
}

fn quiet(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Its own settings for Python could get in the way, and a window must never open.
    c.env_remove("PYTHONPATH").env_remove("PYTHONHOME");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x4000); // No console window, and below everything that the person does.
    }
    c
}

/// Run a program until it ends, and give back everything it wrote, or the time is over.
fn run(mut c: Command, longest: Duration) -> Result<(bool, String), String> {
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    fn reader(pipe: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut all = vec![];
            if let Some(mut p) = pipe { let _ = p.read_to_end(&mut all); }
            String::from_utf8_lossy(&all).into_owned()
        })
    }
    let (out, err) = (reader(child.stdout.take()), reader(child.stderr.take()));
    let began = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s.success()),
            Ok(None) if began.elapsed() < longest => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => break Err(format!("it took longer than {} seconds and was stopped", longest.as_secs())),
            Err(e) => break Err(e.to_string()),
        }
    };
    if ended.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let words = out.join().unwrap_or_default() + &err.join().unwrap_or_default();
    ended.map(|ok| (ok, words))
}

pub struct Blender {
    pub program: PathBuf,
    pub version: (u32, u32),
}
/// A Blender that works. `wanted` is the person's own choice, which is remembered.
pub fn find(wanted: Option<&str>) -> Result<Blender, String> {
    let ask = |p: &Path| -> Result<Blender, String> {
        let mut c = quiet(p);
        c.arg("--version");
        let (_, words) = run(c, Duration::from_secs(40))?;
        let line = words.lines().find(|l| l.trim_start().starts_with("Blender ")).ok_or("it doesn't answer as Blender does")?;
        let version = version(line).ok_or("it doesn't say which version it is")?;
        if version < OLDEST {
            return Err(format!("it is Blender {}.{}, and {}.{} or newer is needed", version.0, version.1, OLDEST.0, OLDEST.1));
        }
        Ok(Blender { program: p.into(), version })
    };
    if let Some(w) = wanted {
        let mut path = PathBuf::from(w.trim().trim_matches('"'));
        if !path.is_absolute() {
            return Err("'blender' must be the full path of the program".into());
        }
        if path.is_dir() {
            path = path.join(if cfg!(windows) { "blender.exe" } else { "blender" });
        }
        let found = ask(&path).map_err(|e| format!("{} can't be used: {e}", path.display()))?;
        let note = note();
        if let Some(f) = note.parent() {
            let _ = std::fs::create_dir_all(f).and_then(|()| std::fs::write(&note, path.to_string_lossy().as_bytes()));
        }
        return Ok(found);
    }
    let mut why = String::new();
    for p in places().into_iter().filter(|p| p.is_file()) {
        match ask(&p) {
            Ok(b) => return Ok(b),
            Err(e) => why = format!(" {} was found, but {e}.", p.display()),
        }
    }
    Err(format!("Blender was not found on this computer.{why} {GET}"))
}

/// What the person has, for AI tools.
pub fn state() -> Value {
    let mut v = match find(None) {
        Ok(b) => json!({ "found": true, "version": format!("{}.{}", b.version.0, b.version.1), "program": b.program }),
        Err(e) => json!({ "found": false, "what_to_do": e }),
    };
    v["allowed"] = json!(pc::scripts_allowed());
    if v["allowed"] == false {
        v["ask_first"] = json!(ASK);
    }
    v
}

/// The part of Blender's words that says what went wrong: the mistake and where it is in the script.
fn reason(words: &str) -> String {
    if let Some(l) = words.lines().find_map(|l| l.strip_prefix("RAILSHOT: ")) {
        return l.into();
    }
    let lines: Vec<&str> = words.lines().filter(|l| !l.trim().is_empty() && !l.contains("Blender quit") && !l.starts_with("Error: script failed")).collect();
    let from = lines.iter().rposition(|l| l.starts_with("Traceback")).map_or(lines.len().saturating_sub(8), |i| i + 1);
    let own: Vec<&str> = lines[from..].iter().copied().filter(|l| !l.contains("runpy") && !l.contains("start.py")).collect();
    let text = own[own.len().saturating_sub(14)..].join("\n");
    if text.is_empty() { "Blender ended without saying why".into() } else { text }
}

/// Where a piece begins: the words of a script, one of the examples, or a piece of the project.
pub fn script(project: &Path, name: &str, own: Option<&str>, from: Option<&str>) -> Result<String, String> {
    let of_piece = |n: &str| clothes::folder(project, n).ok().and_then(|f| std::fs::read_to_string(f.join(SCRIPT)).ok());
    match (own, from) {
        (Some(s), _) => Ok(s.into()),
        (None, Some(f)) => of_piece(f).or_else(|| EXAMPLES.iter().find(|e| e.0 == f).map(|e| e.2.into())).ok_or(format!("there is no script of '{f}'. The examples are {}", EXAMPLES.iter().map(|e| e.0).collect::<Vec<_>>().join(", "))),
        (None, None) => of_piece(name).ok_or(format!("'{name}' has no script yet: pass one as 'script', or begin with an example in 'start_from'")),
    }
}

/// Make a piece of clothing with a script, and put it in the project when it is good. An older one stays as it is until then.
/// Only if the person allows it, and that comes before anything is started, also the Blender in `wanted`.
pub fn make(project: &Path, name: &str, script: &str, wanted: Option<&str>) -> Result<Value, String> {
    if !pc::scripts_allowed() {
        return Err(ASK.into());
    }
    build(project, name, script, wanted)
}
fn build(project: &Path, name: &str, script: &str, wanted: Option<&str>) -> Result<Value, String> {
    let to = clothes::folder(project, name)?;
    let blender = find(wanted)?;
    let began = Instant::now();
    let work = std::env::temp_dir().join(format!("railshot-clothes-{}-{:x}", std::process::id(), began.elapsed().as_nanos() as u64 ^ std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_nanos() as u64)));
    let done = (|| {
        let out = work.join("out");
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        for (f, text) in KIT.iter().copied().chain([("start.py", START), (SCRIPT, script)]) {
            std::fs::write(work.join(f), text).map_err(|e| e.to_string())?;
        }
        let mut c = quiet(&blender.program);
        // Half of the processor is enough, or the person would feel it.
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
        c.args(["--background", "--factory-startup", "-noaudio", "--threads", &threads.to_string(), "--python-exit-code", "1", "--python"]);
        c.arg(work.join("start.py")).arg("--").arg(&out).current_dir(&work);
        let (ok, words) = run(c, LONGEST).map_err(|e| format!("Blender didn't finish: {e}. Use fewer rows, columns or frames"))?;
        if !ok {
            return Err(format!("the script didn't work:\n{}", reason(&words)));
        }
        if !out.join(SHAPE).is_file() {
            return Err("the script ended without a piece. It has to end with save()".into());
        }
        let info: Info = serde_json::from_str(&std::fs::read_to_string(out.join(ABOUT)).map_err(|e| format!("{ABOUT}: {e}"))?).map_err(|e| format!("{ABOUT}: {e}"))?;
        let piece = clothes::open_in(&out, name, info)?;
        std::fs::write(out.join(SCRIPT), script).and_then(|()| std::fs::create_dir_all(&to)).map_err(|e| e.to_string())?;
        for f in [MASKS, ABOUT, SCRIPT, SHAPE] {
            std::fs::copy(out.join(f), to.join(f)).map_err(|e| format!("clothes/{name}/{f} could not be saved: {e}"))?;
        }
        let said: Vec<&str> = words.lines().filter(|l| !l.trim().is_empty() && !["Blender ", "made ", "Read prefs", "Color management", "Fra:"].iter().any(|b| l.starts_with(b))).take(20).collect();
        Ok(json!({
            "name": name, "replaces": piece.info.replaces, "triangles": piece.triangles(), "limit": clothes::MOST_TRIANGLES,
            "script": format!("clothes/{name}/{SCRIPT}"), "seconds": began.elapsed().as_secs(), "blender": format!("{}.{}", blender.version.0, blender.version.1), "script_said": said,
        }))
    })();
    let _ = std::fs::remove_dir_all(&work);
    done
}

pub fn guide() -> String {
    let examples: Vec<String> = EXAMPLES.iter().map(|e| format!("{}: {}", e.0, e.1)).collect();
    format!("{}\n\nEXAMPLES, for start_from\n{}\n\nTHE WHOLE SCRIPT OF hoodie\n{}", include_str!("blender/guide.txt").trim(), examples.join("\n"), EXAMPLES[0].2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_folders_are_read() {
        assert_eq!(version("Blender 5.3.1 LTS"), Some((5, 3)));
        assert_eq!(version("Blender 4.10"), Some((4, 10)));
        assert_eq!(version("Blender"), None);
        let list = "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t}\n}";
        assert_eq!(libraries(list), [PathBuf::from("D:\\Games\\Steam")]);
        assert!(find(Some("blender")).err().unwrap().contains("full path"));
        assert!(find(Some(if cfg!(windows) { "C:\\none\\blender.exe" } else { "/none/blender" })).is_err());
    }

    #[test]
    fn mistakes_say_where_they_are() {
        let words = "Blender 4.0.2\nTraceback (most recent call last):\n  File \"/tmp/start.py\", line 9, in <module>\n  File \"<frozen runpy>\", line 88\n  File \"/tmp/make.py\", line 3, in <module>\nNameError: name 'x' is not defined\nError: script failed, file: 'start.py', exiting.\n\nBlender quit\n";
        let r = reason(words);
        assert!(r.contains("make.py\", line 3") && r.contains("NameError") && !r.contains("runpy") && !r.contains("quit"), "{r}");
        assert!(script(Path::new("/none"), "a", None, None).is_err());
        assert!(script(Path::new("/none"), "a", None, Some("hoodie")).unwrap().contains("save()"));
        for (_, _, s) in EXAMPLES {
            assert!(s.contains("from clothes import *") && s.contains(".save()"));
        }
        assert!(guide().contains("sling-bag"));
    }

    /// The switch belongs to the person: a word for it among the commands of AI tools would be a way around them.
    #[test]
    fn only_the_settings_allow_scripts() {
        for f in [include_str!("app.rs"), include_str!("remote.rs"), include_str!("../../mcp/src/main.rs"), include_str!("doc.rs")] {
            assert!(!f.contains("allow_scripts") && !f.contains("blender-scripts"));
        }
        assert!(ASK.contains("Let AI make clothes with Blender") && guide().contains("\"allowed\""));
    }

    /// Only where there is a Blender: cargo test -- --ignored makes_every_example
    #[test]
    #[ignore = "needs Blender, and takes a few minutes"]
    fn makes_every_example() {
        let p = std::env::temp_dir().join(format!("railshot-blender-{}", std::process::id()));
        for (name, _, s) in EXAMPLES {
            let about = build(&p, name, s, None).unwrap();
            println!("{about}");
            let look = format!(r#"{{"outfit":{{"pieces":["{name}"]}}}}"#);
            crate::character::Character::read(&look).unwrap().make_in(&p).unwrap();
        }
        let e = build(&p, "hoodie", "from clothes import *\nwrong()", None).unwrap_err();
        assert!(e.contains("line 2") && e.contains("wrong"), "{e}");
        assert!(clothes::open(&p, "hoodie").is_ok());
        let _ = std::fs::remove_dir_all(&p);
    }
}

//! What a person opens: it puts in a waiting update and starts the program (`railshot --program`), which is the engine
//! with its home page and editors in one window. It is also the window of the installer and of updates, so that these
//! never have to replace the program they are running in.
#![cfg_attr(windows, windows_subsystem = "windows")]

use railshot_front::{claude, home, pc, project, setup, tray, update, window};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use window::Shape;

const HOME: Shape = Shape { title: "Railshot", size: home::SIZE, flexible: true };
const SETUP: Shape = Shape { title: "Railshot Setup", size: setup::SIZE, flexible: false };

/// How the installer window looks: as Windows is set.
fn dark() -> bool {
    match pc::Settings::load().light {
        pc::Light::Auto => windows_is_dark(),
        l => l == pc::Light::Dark,
    }
}

#[cfg(windows)]
fn windows_is_dark() -> bool {
    let mut c = std::process::Command::new("reg.exe");
    c.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"]);
    pc::quiet(&mut c).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim_end().ends_with("0x0"))
}
#[cfg(not(windows))]
fn windows_is_dark() -> bool {
    false
}

fn start(args: &[String]) -> Result<(), String> {
    let flag = |n: &str| args.iter().any(|a| a == n);
    let value = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    if let Some(file) = value("--setup-ui") {
        let cfg = setup::Config::load(&PathBuf::from(file))?;
        return window::run(SETUP, Box::new(setup::Setup::new(cfg, dark())));
    }
    if flag("--update-ui") {
        let cfg = setup::Config::update(value("--update-ui").map(Into::into));
        return window::run(Shape { title: "Railshot Update", ..SETUP }, Box::new(setup::Setup::new(cfg, dark())));
    }
    if flag("--connect") {
        return claude::connect().1;
    }
    if flag("--disconnect") {
        // The uninstaller asks for this.
        return claude::disconnect().1;
    }
    if let Some(what) = value("--picture") {
        return picture(&what, &value("--out").ok_or("--out is missing")?, args);
    }
    // A project that somebody opened with a double click.
    let asked = args.first().filter(|a| !a.starts_with("--")).map(|f| project::folder(&PathBuf::from(f))).transpose()?;
    if pc::only_one().is_none() {
        // Right after an update the old one may still be closing.
        if flag("--no-update") {
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
        if pc::only_one().is_none() {
            if let Some(f) = &asked {
                project::ask_for(f)?;
            }
            window::to_front(HOME.title);
            return Ok(());
        }
    }
    // No window is open, so a project that somebody asked one for was never opened. It must not come up later by itself.
    let _ = project::asked_for();
    let mut settings = pc::Settings::load();
    if let Some(f) = &asked {
        // Kept, because an update may come before it.
        std::fs::create_dir_all(f.join("scenes")).map_err(|e| format!("{}: {e}", f.display()))?;
        settings.project = Some(f.clone());
        settings.save()?;
    }
    if !flag("--no-update") && settings.updates && pc::examples().is_some() && update::ready().is_some() && update::tries(false) < 3 {
        return update::open_screen();
    }
    // While developing, the usual one is the folder with the source, whatever the settings say.
    let usual = pc::project(&mut settings)?;
    let mut program = pc::start_engine(asked.as_ref().unwrap_or(&usual))?;
    // Only until it is open for sure. If it can't, somebody has to say why.
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        match program.try_wait() {
            Ok(Some(end)) if !end.success() => return Err(format!("Railshot stopped: {} ({end})", pc::why_it_stopped())),
            Ok(Some(_)) => break,
            _ => {}
        }
    }
    Ok(())
}

/// Pictures of these windows for the README and for checking them: `home:theme=3`, `setup:working`, `update:done`, `tray:tests=3` or `uninstall:welcome`.
fn picture(what: &str, out: &str, args: &[String]) -> Result<(), String> {
    let value = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let (kind, scene) = what.split_once(':').unwrap_or((what, ""));
    let dark = args.iter().any(|a| a == "--dark");
    let number = |n: &str, or: f64| value(n).and_then(|v| v.parse().ok()).unwrap_or(or);
    let presses: Vec<[f32; 2]> = value("--press").unwrap_or_default().split(';').filter_map(|p| p.split_once(',')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect();
    let (scale, seconds) = (number("--scale", 1.0) as f32, number("--seconds", 1.0));
    if kind == "home" {
        let mut view = home::Home::demo(scene, dark, value("--root").unwrap_or_else(|| ".".into()).into());
        let size = value("--size").and_then(|s| s.split_once('x').and_then(|(w, h)| Some(egui::vec2(w.parse().ok()?, h.parse().ok()?)))).unwrap_or(home::SIZE);
        return window::photograph(&Shape { size, ..HOME }, &mut view, scale, seconds, scene.contains("watch"), &presses, out.as_ref());
    }
    if kind == "tray" {
        let shape = Shape { title: "", size: tray::SIZE, flexible: false };
        return window::photograph(&shape, &mut tray::Flyout::demo(scene, dark), scale, seconds, false, &presses, out.as_ref());
    }
    let mut cfg = setup::Config::update(None);
    cfg.mode = match kind {
        "setup" => setup::Mode::Install,
        "update" => setup::Mode::Update,
        "uninstall" => setup::Mode::Uninstall,
        _ => return Err(format!("there is no picture called '{kind}'")),
    };
    if kind != "update" {
        cfg.version = pc::VERSION.into();
    }
    (cfg.demo, cfg.installed) = (Some(scene.into()), value("--installed").unwrap_or_default());
    window::photograph(&SETUP, &mut setup::Setup::new(cfg, dark), scale, seconds, false, &presses, out.as_ref())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = start(&args) {
        eprintln!("{e}");
        pc::log(&e);
        // Once the real installer runs, its plain pages must not come up as well.
        if setup::STARTED.load(Relaxed) {
            return;
        }
        if args.first().is_none_or(|a| !a.starts_with("--")) {
            pc::complain(&e);
        }
        std::process::exit(1);
    }
}

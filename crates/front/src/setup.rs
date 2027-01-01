//! The window of the installer, the uninstaller and the updates. The R of our logo fills up while it works.
//!
//! The installer is made with NSIS and does the real work. When a person starts it, it unpacks this program, starts it
//! with `--setup-ui FILE` and waits. This window then runs the same installer again without a window of its own, and follows
//! the steps that it writes into a file. If this window can't open, it ends with an error, and the installer shows its plain pages.

use crate::look::{self, Kind, Palette, icon};
use crate::window::{Asks, View};
use crate::{pc, update};
use egui::{Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SIZE: Vec2 = vec2(840.0, 540.0);
const TITLE: f32 = 46.0;
const STAGE: f32 = 300.0;

/// The real installer has been started: from then on the plain pages must not come up, whatever happens here.
pub static STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Install,
    Uninstall,
    Update,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub version: String,
    /// The version that is on this PC already, or nothing.
    pub installed: String,
    pub installer: PathBuf,
    /// What the installer was started with, passed on.
    pub params: String,
    pub progress: PathBuf,
    /// What to open at the end.
    pub launch: Option<PathBuf>,
    /// Only pretend, for pictures of this window: `welcome`, `working`, `done` or `failed`.
    pub demo: Option<String>,
}

/// What NSIS writes: UTF-16 with a mark, or plain text.
fn ini(bytes: &[u8]) -> HashMap<String, String> {
    let text = match bytes.strip_prefix(&[0xff, 0xfe]) {
        Some(b) => String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(bytes).into(),
    };
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect()
}

impl Config {
    pub fn load(file: &Path) -> Result<Self, String> {
        let mut all = ini(&std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?);
        let mut get = |k: &str| all.remove(k).unwrap_or_default();
        Ok(Self {
            mode: if get("mode") == "uninstall" { Mode::Uninstall } else { Mode::Install },
            version: get("version"),
            installed: get("installed"),
            installer: get("installer").into(),
            params: get("params"),
            progress: get("progress").into(),
            launch: Some(get("launch")).filter(|l| !l.is_empty()).map(Into::into),
            demo: None,
        })
    }

    pub fn update(app: Option<PathBuf>) -> Self {
        Self { mode: Mode::Update, version: String::new(), installed: String::new(), installer: PathBuf::new(), params: String::new(), progress: update::folder().join("progress.txt"), launch: app, demo: None }
    }

    /// A PC that already has it: put in a newer one, the same one again, or an older one.
    fn over(&self) -> Option<&'static str> {
        if self.mode != Mode::Install || self.installed.is_empty() {
            None
        } else if update::is_newer(&self.version, &self.installed) {
            Some("Update")
        } else if update::is_newer(&self.installed, &self.version) {
            Some("Downgrade")
        } else {
            Some("Repair")
        }
    }

    /// For the run without a window. What the person gave comes last, because NSIS wants its folder there.
    fn args(&self) -> String {
        format!("/S /PROGRESS=\"{}\" {}", self.progress.display(), self.params.trim()).trim_end().into()
    }
}

/// What the run has told us so far.
#[derive(Clone, Debug, Default, PartialEq)]
struct Run {
    steps: Vec<String>,
    total: usize,
    /// How far the last step is, where that is known.
    part: f32,
    done: Option<Result<(), String>>,
    /// An update that found nothing newer.
    nothing: bool,
    version: String,
}

/// Lines such as `3|9|Copying the engine`, and `done` at the end. True once that is there.
fn follow(text: &str, run: &mut Run) -> bool {
    run.steps.clear();
    for l in text.lines() {
        let mut p = l.trim().splitn(3, '|');
        if let (Some(_), Some(n), Some(words)) = (p.next(), p.next(), p.next()) {
            run.total = n.parse().unwrap_or(run.total);
            run.steps.push(words.into());
        }
    }
    run.total = run.total.max(run.steps.len());
    text.lines().any(|l| l.trim() == "done")
}

#[cfg(windows)]
fn start(program: &Path, args: &str) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(program).raw_arg(args).spawn()
}
#[cfg(not(windows))]
fn start(_: &Path, _: &str) -> std::io::Result<std::process::Child> {
    Err(std::io::Error::other("the installer is for Windows"))
}

/// Run the installer and tell `report` what it is doing, until it has finished.
fn install(program: &Path, args: &str, progress: &Path, uninstall: bool, mut report: impl FnMut(&str) -> bool) -> Result<(), String> {
    let _ = std::fs::remove_file(progress);
    let mut child = start(program, args).map_err(|e| format!("The installer couldn't be started ({e})."))?;
    let (began, mut ended) = (Instant::now(), None);
    loop {
        std::thread::sleep(Duration::from_millis(60));
        let text = std::fs::read(progress).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if report(&text) {
            return Ok(());
        }
        if ended.is_none()
            && let Ok(Some(s)) = child.try_wait()
        {
            ended = Some((Instant::now(), s.code()));
        }
        // An uninstaller hands over to a copy of itself and leaves, so there the last line counts.
        let patience = if uninstall { Duration::from_secs(90) } else { Duration::from_millis(400) };
        if let Some((at, code)) = ended
            && at.elapsed() > patience
        {
            return match code {
                Some(0) if !uninstall => Ok(()),
                Some(c) => Err(format!("It stopped early (code {c}).")),
                None => Err("It stopped early.".into()),
            };
        }
        if began.elapsed() > Duration::from_secs(900) {
            return Err("It took too long.".into());
        }
    }
}

fn work(cfg: &Config, run: &Mutex<Run>, ctx: &egui::Context) {
    let uninstall = cfg.mode == Mode::Uninstall;
    let result = install(&cfg.installer, &cfg.args(), &cfg.progress, uninstall, |text| {
        let done = run.lock().is_ok_and(|mut r| follow(text, &mut r));
        ctx.request_repaint();
        done
    });
    if let Err(e) = &result {
        pc::log(&format!("setup: {e}"));
    }
    if let Ok(mut r) = run.lock() {
        r.done = Some(result);
    }
}

/// Look for a newer version, download it and put it in.
fn work_on_update(cfg: &Config, run: &Mutex<Run>, ctx: &egui::Context) {
    let step = |steps: &[String], total: usize, part: f32| {
        if let Ok(mut r) = run.lock() {
            (r.steps, r.total, r.part) = (steps.to_vec(), total, part);
        }
        ctx.request_repaint();
    };
    let mut steps = vec!["Looking for a newer version".to_string()];
    step(&steps, 9, 0.0);
    let result = (|| {
        update::tries(true);
        // One that is here already needs no internet.
        let Some(new) = update::ready().map_or_else(update::check, |r| Ok(Some(r)))? else { return Ok(true) };
        if let Ok(mut r) = run.lock() {
            r.version.clone_from(&new.version);
        }
        steps.push(format!("Downloading Railshot {}", new.version));
        let got = Arc::new(AtomicU64::new(0));
        let (n, own) = (new.clone(), got.clone());
        let download = std::thread::spawn(move || update::download(&n, &own));
        while !download.is_finished() {
            step(&steps, 9, got.load(Relaxed) as f32 / new.size as f32);
            std::thread::sleep(Duration::from_millis(80));
        }
        let file = download.join().map_err(|_| "The download stopped by itself".to_string())??;
        let args = format!("/S /PROGRESS=\"{}\"", cfg.progress.display());
        // Into the folder where the program is, wherever that may be.
        let to = cfg.launch.as_deref().and_then(Path::parent).map(|f| format!(" /D={}", f.display())).unwrap_or_default();
        install(&file, &format!("{args}{to}"), &cfg.progress, false, |text| {
            let mut own = Run::default();
            let done = follow(text, &mut own);
            let all: Vec<String> = steps.iter().chain(&own.steps).cloned().collect();
            step(&all, own.total.max(6) + 2, 0.0);
            done
        })?;
        Ok(false)
    })();
    if let Ok(mut r) = run.lock() {
        r.nothing = result == Ok(true);
        r.done = Some(result.map(drop));
        if let Some(Err(e)) = &r.done {
            pc::log(&format!("update: {e}"));
        }
    }
    ctx.request_repaint();
}

/// For pictures: goes through the steps without doing anything.
fn pretend(cfg: &Config, run: &Mutex<Run>) {
    let words = match cfg.mode {
        Mode::Uninstall => &["Closing Railshot", "Taking the shortcuts away", "Letting go of Claude", "Removing the files"][..],
        Mode::Install => &["Getting the folder ready", "Copying the engine", "Copying the tools for AI", "Copying the example games", "Adding the shortcuts", "Adding the uninstaller"],
        Mode::Update => &["Looking for a newer version", "Downloading Railshot 0.3.0", "Getting the folder ready", "Copying the engine", "Copying the tools for AI", "Copying the example games", "Adding the shortcuts", "Adding the uninstaller"],
    };
    let Ok(mut r) = run.lock() else { return };
    (r.total, r.version) = (words.len(), if cfg.mode == Mode::Update { "0.3.0".into() } else { String::new() });
    let some = if cfg.demo.as_deref() == Some("working") { words.len() * 2 / 3 } else { words.len() };
    r.steps = words[..some].iter().map(|w| w.to_string()).collect();
    r.done = match cfg.demo.as_deref() {
        Some("done") => Some(Ok(())),
        Some("failed") => Some(Err("GitHub can't be reached right now".into())),
        _ => None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Welcome,
    Working,
    Done,
    Failed,
}

pub struct Setup {
    cfg: Config,
    colours: Palette,
    step: Step,
    /// When this step began, in the window's own time.
    since: f64,
    run: Arc<Mutex<Run>>,
    /// How full the R is.
    full: f32,
    begun: bool,
}

/// Slow at both ends.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Setup {
    pub fn new(cfg: Config, dark: bool) -> Self {
        let full = if cfg.demo.as_deref() == Some("done") { 0.97 } else { 0.0 };
        Self { cfg, colours: if dark { look::DARK } else { look::LIGHT }, step: Step::Welcome, since: 0.0, run: Arc::default(), full, begun: false }
    }

    fn go(&mut self, ui: &Ui, step: Step) {
        self.step = step;
        self.since = ui.input(|i| i.time);
    }

    fn begin(&mut self, ui: &Ui) {
        self.go(ui, Step::Working);
        self.full = self.full.min(0.97) * if self.cfg.demo.is_some() { 1.0 } else { 0.0 };
        self.run = Arc::default();
        let (cfg, run, ctx) = (self.cfg.clone(), self.run.clone(), ui.ctx().clone());
        if cfg.demo.is_some() {
            return pretend(&cfg, &run);
        }
        STARTED.store(true, Relaxed);
        std::thread::spawn(move || if cfg.mode == Mode::Update { work_on_update(&cfg, &run, &ctx) } else { work(&cfg, &run, &ctx) });
    }

    fn open_app(&self) {
        let Some(app) = &self.cfg.launch else { return };
        let mut c = std::process::Command::new(app);
        if self.cfg.mode == Mode::Update {
            // It must not come straight back here.
            c.arg("--no-update");
        }
        if let Some(f) = app.parent() {
            c.current_dir(f);
        }
        if let Err(e) = c.spawn() {
            pc::log(&format!("{}: {e}", app.display()));
        }
    }

    /// The words beside the R.
    fn speech(&self, run: &Run) -> String {
        let c = &self.cfg;
        match (self.step, c.mode) {
            (Step::Welcome, Mode::Uninstall) => "I can take Railshot off this PC. The games you have made stay where they are.".into(),
            (Step::Welcome, _) => match c.over() {
                Some("Update") => format!("Railshot {} is on this PC already. Shall I update it to {}? Your games stay as they are.", c.installed, c.version),
                Some("Downgrade") => format!("This PC has {}, which is newer than this installer. I can put {} back if you want.", c.installed, c.version),
                Some(_) => "This version is on this PC already. I can put it in again to repair it. Your games stay as they are.".into(),
                None => "Welcome! Say what game you want, or build it yourself. This only takes a moment.".into(),
            },
            (Step::Working, _) => run.steps.last().map_or("Getting ready...".into(), |s| format!("{s}...")),
            (Step::Done, Mode::Uninstall) => "All gone. Thank you for trying Railshot!".into(),
            (Step::Done, Mode::Update) if run.nothing => "Nothing to do. Opening Railshot.".into(),
            (Step::Done, Mode::Update) => "All done! Opening the new Railshot.".into(),
            (Step::Done, _) => "All done! Open Railshot, connect Claude and make your first game.".into(),
            (Step::Failed, Mode::Update) => "That didn't work this time. I'll open Railshot as it is.".into(),
            (Step::Failed, _) => "That didn't work. It's safe to try again.".into(),
        }
    }

    fn title(&self, run: &Run) -> String {
        match (self.step, self.cfg.mode) {
            (Step::Welcome, Mode::Uninstall) => "Remove Railshot".into(),
            (Step::Welcome, _) => format!("{} Railshot", self.cfg.over().unwrap_or("Install")),
            (Step::Working, Mode::Uninstall) => "Removing".into(),
            (Step::Working, Mode::Update) => "Updating Railshot".into(),
            (Step::Working, _) if self.cfg.over() == Some("Update") => "Updating".into(),
            (Step::Working, _) => "Installing".into(),
            (Step::Done, Mode::Uninstall) => "Railshot is removed".into(),
            (Step::Done, Mode::Update) if run.nothing => "You have the newest one".into(),
            (Step::Done, Mode::Update) => "Railshot is up to date".into(),
            (Step::Done, _) if self.cfg.over() == Some("Update") => "Railshot is up to date".into(),
            (Step::Done, _) => "Railshot is ready".into(),
            (Step::Failed, Mode::Update) => "Not updated this time".into(),
            (Step::Failed, _) => "That didn't work".into(),
        }
    }
}

impl View for Setup {
    fn may_close(&mut self) -> bool {
        // Nobody closes the window half-way through.
        self.step != Step::Working
    }

    fn ui(&mut self, ui: &mut Ui, asks: &mut Asks) {
        let c = self.colours;
        look::recolour(ui.ctx(), &c);
        let time = ui.input(|i| i.time);
        if !self.begun {
            self.begun = true;
            self.since = time;
            if self.cfg.mode == Mode::Update || self.cfg.demo.as_deref().is_some_and(|d| d != "welcome") {
                self.begin(ui);
            }
        }
        let run = self.run.lock().map(|r| r.clone()).unwrap_or_default();
        if self.step == Step::Working {
            // The R catches up smoothly with what has really been done.
            let steps = if run.total > 0 { (run.steps.len() as f32 - 1.0 + run.part).max(0.0) / run.total as f32 } else { 0.0 };
            let (goal, speed) = match run.done {
                Some(Ok(())) => (1.0, 0.75),
                _ => (steps.min(0.97), 0.42),
            };
            let dt = ui.input(|i| i.stable_dt).min(0.05);
            self.full = (self.full + dt * speed).min(goal).max(self.full);
            match run.done {
                Some(Ok(())) if self.full >= 0.999 => self.go(ui, Step::Done),
                Some(Err(_)) => self.go(ui, Step::Failed),
                _ => {}
            }
        }
        let since = (time - self.since) as f32;
        let all = ui.max_rect();
        let p = ui.painter().clone();
        look::ground(&p, &c, all, pos2(all.left() + STAGE * 0.5, all.bottom() - 40.0), 430.0);

        // The strip at the top moves the window.
        let strip = Rect::from_min_size(all.min, vec2(all.width(), TITLE));
        if ui.interact(strip, ui.scope_id().with("strip"), Sense::drag()).drag_started() {
            asks.drag = true;
        }
        let y = strip.center().y + 2.0;
        let width = look::logo(&p, pos2(all.left() + 26.0, y), 17.0, c.dark);
        let tag = match self.cfg.mode {
            Mode::Install => "Setup",
            Mode::Uninstall => "Uninstall",
            Mode::Update => "Update",
        };
        let g = look::galley(&p, tag, 12.0, 500.0, c.muted, f32::INFINITY);
        let r = Rect::from_min_size(pos2(all.left() + 26.0 + width + 14.0, y - 11.0), vec2(g.size().x + 18.0, 22.0));
        p.rect_filled(r, look::round(11.0), c.ink.gamma_multiply(0.08));
        p.galley(r.center() - g.size() * 0.5, g, c.muted);
        let x = all.right() - 28.0;
        if self.step != Step::Working && self.cfg.mode != Mode::Update && look::round_button(ui, &c, "Close", pos2(x, y), 32.0, icon::CLOSE, None).clicked() {
            asks.close = true;
        }
        if look::round_button(ui, &c, "Minimise", pos2(x - 38.0, y), 32.0, icon::MINIMISE, None).clicked() {
            asks.minimise = true;
        }

        self.stage(&p, &c, all, time as f32, since, &self.speech(&run));

        let card = Rect::from_min_max(pos2(all.left() + STAGE + 30.0, strip.bottom() + 8.0), all.max - vec2(26.0, 26.0));
        look::panel(&p, &c, card, 30.0);
        let inner = card.shrink2(vec2(34.0, 30.0));
        let come = out(since / 0.34);
        {
            let mut p = p.with_clip_rect(card.shrink(2.0));
            p.set_opacity(come);
            self.body(&p, &c, inner.translate(vec2((1.0 - come) * 26.0, 0.0)), since, time as f32, &run);
        }
        self.foot(ui, &c, inner, since, asks, &run);
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
}

impl Setup {
    /// The R on its light, with the words above it.
    fn stage(&self, p: &egui::Painter, c: &Palette, all: Rect, time: f32, since: f32, words: &str) {
        let at = pos2(all.left() + STAGE * 0.5 + 12.0, all.bottom() - 122.0);
        let working = self.step == Step::Working;
        // It breathes, and hops when something is finished.
        let hop = if matches!(self.step, Step::Done | Step::Welcome) && since < 0.46 { -26.0 * (since / 0.46 * std::f32::consts::PI).sin() } else { 0.0 };
        let r_at = at + vec2(0.0, (time * 1.6).sin() * 3.0 + hop);
        let pad = 0.55 + if working { 0.2 * (time * 3.0).sin() } else { 0.0 };
        p.add(egui::Shape::Ellipse(egui::epaint::EllipseShape::filled(at + vec2(0.0, 84.0), vec2(78.0, 9.0), Color32::from_black_alpha(if c.dark { 90 } else { 22 }))));
        look::glow(p, at + vec2(0.0, 40.0), 150.0, look::ORANGE, pad * 0.5);
        self.letter(p, c, r_at, 178.0, time, since);
        if self.step == Step::Done && self.cfg.mode != Mode::Uninstall {
            sparks(p, at - vec2(0.0, 60.0), since);
        }

        let box_ = Rect::from_min_max(pos2(all.left() + 30.0, TITLE + 14.0), pos2(all.left() + STAGE + 6.0, at.y - 104.0));
        let whole = look::galley(p, words, 15.0, 450.0, c.ink, box_.width() - 40.0);
        let open = out(since / 0.3);
        let r = Rect::from_min_max(pos2(box_.left(), box_.bottom() - whole.size().y - 34.0), box_.max).translate(vec2(0.0, (1.0 - open) * 10.0));
        let mut p = p.clone();
        p.set_opacity(open);
        look::shadow(&p, c, r, 24.0, 12, 34, 0.12);
        p.rect_filled(r, look::round(24.0), c.panel);
        let x = at.x;
        p.add(Shape::convex_polygon(vec![pos2(x - 11.0, r.bottom() - 1.0), pos2(x + 11.0, r.bottom() - 1.0), pos2(x - 3.0, r.bottom() + 13.0)], c.panel, Stroke::NONE));
        // The words come one after the other. While it works they change so often that they are there at once.
        let n = if working { usize::MAX } else { ((since - 0.12).max(0.0) * 16.0) as usize };
        let shown: Vec<&str> = words.split(' ').take(n).collect();
        let g = look::galley(&p, &shown.join(" "), 15.0, 450.0, c.ink, box_.width() - 40.0);
        p.galley(r.min + vec2(20.0, 17.0), g, c.ink);
    }

    /// The R, filled with orange from below like a glass, with a wave on top.
    fn letter(&self, p: &egui::Painter, c: &Palette, at: Pos2, width: f32, time: f32, since: f32) {
        let r = look::mark_rect(p, at, width);
        let full = match (self.step, self.cfg.mode) {
            (Step::Done, Mode::Uninstall) => 0.0,
            // Removing drains it.
            (_, Mode::Uninstall) => 1.0 - self.full,
            (Step::Welcome, _) => 0.0,
            _ => self.full,
        };
        let empty = if c.dark { Color32::from_rgb(0x3a, 0x3a, 0x40) } else { c.ink };
        look::mark_part(p, look::MARK_BODY, at, width, empty, 0.0);
        if full > 0.0 {
            // The letter reaches from 5 to 95 hundredths of its field.
            let level = r.bottom() - r.height() * (0.05 + 0.96 * full);
            let calm = if self.step == Step::Working { 1.0 } else { (1.0 - since / 0.8).clamp(0.0, 1.0) };
            const SLICES: usize = 60;
            for i in 0..SLICES {
                let x = |i: usize| r.left() + r.width() * i as f32 / SLICES as f32;
                let mid = i as f32 / SLICES as f32;
                let wave = ((mid * 11.0 + time * 4.2).sin() * 3.0 + (mid * 19.0 - time * 3.1).sin() * 1.6) * calm;
                let cut = Rect::from_min_max(pos2(x(i), (level + wave).min(r.bottom())), pos2(x(i + 1), r.bottom() + 1.0));
                look::mark_part(&p.with_clip_rect(cut), look::MARK_BODY, at, width, look::ORANGE, 0.0);
            }
        }
        // The cut stays visible on the orange, and shines when it is full.
        let on_orange = Color32::from_rgb(0xff, 0xe3, 0xd6);
        let cut_level = ((full - 0.5) / 0.15).clamp(0.0, 1.0);
        look::mark_part(p, look::MARK_CUT, at, width, look::mix(look::ORANGE, on_orange, cut_level), 0.0);
        if self.step == Step::Done && full > 0.5 && since < 0.7 {
            let flash = 1.0 - since / 0.7;
            look::glow(p, at, width * 0.9, Color32::from_rgb(0xff, 0x9a, 0x6a), 0.7 * flash * flash);
        }
    }

    fn rows(&self) -> (String, Vec<String>) {
        let c = &self.cfg;
        let own = |r: &[&str]| r.iter().map(|r| r.to_string()).collect();
        match (c.mode, c.over()) {
            (Mode::Uninstall, _) => ("This takes the engine and its tools off this PC.".into(), own(&["Railshot and its shortcuts", "The connection to Claude", "Your games in the Railshot folder stay"])),
            (_, Some(_)) => (
                format!("Version {} is on this PC, and this installer has {}. Your games and settings are kept.", c.installed, c.version),
                vec![format!("Railshot {} replaces {}", c.version, c.installed), "Your games stay as they are".into(), "Claude stays connected".into()],
            ),
            _ => (
                "A game engine for all kinds of games. Make them by hand, or tell your AI what you want.".into(),
                own(&["The engine, its editor and the studio", "Eleven small games to start from", "New versions come by themselves", "Only for you, no admin rights needed"]),
            ),
        }
    }

    fn body(&self, p: &egui::Painter, c: &Palette, r: Rect, since: f32, time: f32, run: &Run) {
        let order = if self.cfg.mode == Mode::Update { vec![Step::Working, Step::Done] } else { vec![Step::Welcome, Step::Working, Step::Done] };
        let label = match self.step {
            _ if self.cfg.mode == Mode::Update => "Update".into(),
            Step::Failed => "Not finished".into(),
            s => format!("Step {} of {}", order.iter().position(|o| *o == s).unwrap_or(0) + 1, order.len()),
        };
        let mut y = look::text(p, r.min, Align2::LEFT_TOP, &label, 13.0, 500.0, if c.dark { look::HOT } else { Color32::from_rgb(0xc8, 0x35, 0x06) }).bottom() + 6.0;
        y = look::text(p, pos2(r.left(), y), Align2::LEFT_TOP, &self.title(run), 28.0, 600.0, c.ink).bottom() + 6.0;
        let plain = |y: f32, words: &str| look::lines(p, pos2(r.left(), y), Align2::LEFT_TOP, words, 15.0, 400.0, c.muted, r.width()).bottom();
        match self.step {
            Step::Welcome => {
                let (intro, rows) = self.rows();
                y = plain(y, &intro) + 16.0;
                for (i, row) in rows.iter().enumerate() {
                    let a = out((since - 0.12 - i as f32 * 0.09) / 0.33);
                    let at = pos2(r.left() + 15.0 + (1.0 - a) * 14.0, y + 15.0);
                    let mut p = p.clone();
                    p.set_opacity(a * p.opacity());
                    let stays = self.cfg.mode == Mode::Uninstall && i == rows.len() - 1;
                    let path = if self.cfg.mode == Mode::Uninstall && !stays { icon::TRASH } else { icon::CHECK };
                    look::tile(&p, c, Rect::from_center_size(at, Vec2::splat(30.0)), path, look::HOT);
                    look::text(&p, at + vec2(29.0, 0.0), Align2::LEFT_CENTER, row, 15.0, 450.0, c.ink);
                    y += 40.0;
                }
            }
            Step::Working => {
                y = plain(y, if self.cfg.mode == Mode::Update { "Railshot opens again by itself when this is done." } else { "You can keep using this PC." }) + 14.0;
                let shown = if self.cfg.mode == Mode::Update || self.cfg.mode == Mode::Install { self.full } else { self.full };
                let n = look::text(p, pos2(r.left() - 3.0, y), Align2::LEFT_TOP, &format!("{:.0}", shown * 100.0), 62.0, 400.0, c.ink);
                look::text(p, pos2(n.right() + 6.0, n.bottom() - 16.0), Align2::LEFT_BOTTOM, "%", 20.0, 400.0, c.muted);
                y = n.bottom() + 4.0;
                let count = 44;
                let gap = r.width() / count as f32;
                for i in 0..count {
                    let on = ((shown * count as f32) - i as f32).clamp(0.0, 1.0);
                    p.circle_filled(pos2(r.left() + gap * (i as f32 + 0.5), y + 4.0), 2.6 + 0.8 * on, look::mix(c.dots, look::ORANGE, on));
                }
                y += 24.0;
                let first = run.steps.len().saturating_sub(4);
                for (i, s) in run.steps.iter().enumerate().skip(first) {
                    let at = pos2(r.left() + 9.0, y + 13.0);
                    if i + 1 < run.steps.len() || run.done.is_some() {
                        look::icon(p, icon::CHECK, at, 16.0, 2.2, look::ORANGE);
                        look::text(p, at + vec2(18.0, 0.0), Align2::LEFT_CENTER, s, 14.0, 400.0, c.muted);
                    } else {
                        let beat = 0.5 + 0.5 * (time * 5.0).sin();
                        p.circle_filled(at, 4.0 + 5.0 * beat, look::ORANGE.gamma_multiply(0.25 * (1.0 - beat)));
                        p.circle_filled(at, 4.0, look::ORANGE);
                        look::text(p, at + vec2(18.0, 0.0), Align2::LEFT_CENTER, s, 14.0, 500.0, c.ink);
                    }
                    y += 27.0;
                }
            }
            Step::Done => {
                let words = match self.cfg.mode {
                    Mode::Uninstall => "Everything it added to this PC is gone again.",
                    Mode::Update if run.nothing => "There is no newer version right now.",
                    Mode::Update => "The new version is in. Opening it now.",
                    Mode::Install => "You'll find it on the desktop and in the Start menu.",
                };
                y = plain(y, words) + 26.0;
                let a = out((since - 0.15) / 0.45);
                let badge = Rect::from_center_size(pos2(r.left() + 32.0, y + 32.0), Vec2::splat(60.0 * (0.8 + 0.2 * a)));
                look::glow(p, badge.center(), 74.0, look::ORANGE, 0.4 * a);
                look::tile(p, c, badge, icon::CHECK, look::HOT);
                let what = match self.cfg.mode {
                    Mode::Uninstall => "Removed",
                    Mode::Update if run.nothing => "No update needed",
                    Mode::Update => "Updated",
                    Mode::Install => "Installed",
                };
                look::text(p, pos2(r.left() + 82.0, y + 21.0), Align2::LEFT_CENTER, what, 17.0, 600.0, c.ink);
                let version = [&run.version, &self.cfg.version].into_iter().find(|v| !v.is_empty()).map_or(pc::VERSION, |v| v);
                look::text(p, pos2(r.left() + 82.0, y + 44.0), Align2::LEFT_CENTER, &format!("Railshot {version}"), 14.0, 400.0, c.muted);
            }
            Step::Failed => {
                let why = match &run.done {
                    Some(Err(e)) => format!("{}.", e.trim_end_matches('.')),
                    _ => String::new(),
                };
                y = plain(y, &why) + 12.0;
                plain(y, if self.cfg.mode == Mode::Update { "Nothing was changed. It will be tried again later." } else { "Close Railshot if it is open and try again. If that doesn't help, restart this PC first." });
            }
        }
    }

    fn foot(&mut self, ui: &mut Ui, c: &Palette, inner: Rect, since: f32, asks: &mut Asks, run: &Run) {
        let p = ui.painter().clone();
        let count = if self.cfg.mode == Mode::Update { 2 } else { 3 };
        let now = match self.step {
            Step::Welcome => 0,
            Step::Working => count - 2,
            _ => count - 1,
        };
        let y = inner.bottom() - 22.0;
        let mut x = inner.left();
        for i in 0..count {
            let on = ui.ctx().animate_bool_with_time(ui.scope_id().with(("dot", i)), i == now, 0.22);
            let width = 7.0 + 17.0 * ease(on);
            p.rect_filled(Rect::from_min_size(pos2(x, y - 3.5), vec2(width, 7.0)), look::round(3.5), look::mix(c.dots, look::ORANGE, on));
            x += width + 6.0;
        }
        if self.step == Step::Welcome && !self.cfg.version.is_empty() {
            look::text(&p, pos2(x + 10.0, y), Align2::LEFT_CENTER, &format!("Version {}", self.cfg.version), 13.0, 400.0, c.muted);
        }
        if self.cfg.mode == Mode::Update {
            // Nothing to press: when it is over, Railshot opens again by itself.
            let stay = match self.step {
                Step::Done if run.nothing => 3.2,
                Step::Done => 2.6,
                Step::Failed => 7.0,
                _ => f32::INFINITY,
            };
            if since > stay && self.cfg.demo.is_none() {
                self.since = f64::INFINITY; // Only once.
                self.open_app();
                asks.close = true;
            }
            return;
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && since > 0.2;
        let mut right = pos2(inner.right(), y - 23.0);
        let mut button = |kind: Kind, words: &str| {
            let (a, r) = look::pill(ui, c, right, true, 46.0, kind, None, words);
            right.x = r.left() - 10.0;
            a.clicked()
        };
        match self.step {
            Step::Welcome => {
                let words = if self.cfg.mode == Mode::Uninstall { "Uninstall" } else { self.cfg.over().unwrap_or("Install") };
                let (yes, no) = (button(Kind::Hot, words), button(Kind::Plain, "Cancel"));
                if yes || enter {
                    self.begin(ui);
                } else if no {
                    asks.close = true;
                }
            }
            Step::Working => {}
            Step::Done => {
                if self.cfg.mode == Mode::Install && (self.cfg.demo.is_some() || self.cfg.launch.as_ref().is_some_and(|l| l.exists())) {
                    if button(Kind::Hot, "Open Railshot") || enter {
                        self.open_app();
                        asks.close = true;
                    }
                    asks.close |= button(Kind::Plain, "Close");
                } else {
                    asks.close = button(Kind::Hot, "Finish") || enter;
                }
            }
            Step::Failed => {
                let (again, no) = (button(Kind::Hot, "Try again"), button(Kind::Plain, "Close"));
                if again || enter {
                    self.begin(ui);
                } else if no {
                    asks.close = true;
                }
            }
        }
    }
}

/// Sparks fly off when it is finished.
fn sparks(p: &egui::Painter, from: Pos2, since: f32) {
    let t = since / 1.5;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    for i in 0..22 {
        let f = i as f32;
        let dir = Vec2::angled(-std::f32::consts::PI * (0.1 + 0.8 * (f * 0.618).fract()));
        let speed = 170.0 + 130.0 * (f * 0.37).fract();
        let at = from + dir * speed * since + vec2(0.0, 260.0 * since * since);
        // Along the way they fly, like the cut in the letter.
        let way = (dir * speed + vec2(0.0, 520.0 * since)).normalized() * (5.0 + 5.0 * (f * 0.21).fract());
        let color = [look::ORANGE, look::HOT, Color32::from_rgb(0xff, 0xb0, 0x8a)][i % 3].gamma_multiply((1.0 - t).powf(0.7));
        p.line_segment([at - way * 0.5, at + way * 0.5], Stroke::new(3.0, color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_installer_writes() {
        let plain = "[setup]\r\nmode=install\r\nversion=0.2.0\r\nparams=/D=C:\\My games\\Railshot\r\n";
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain(plain.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for bytes in [plain.as_bytes().to_vec(), wide] {
            let all = ini(&bytes);
            assert!(all["version"] == "0.2.0" && all["params"] == "/D=C:\\My games\\Railshot");
        }
    }

    #[test]
    fn follows_the_steps() {
        let mut run = Run::default();
        assert!(!follow("1|3|Getting ready\r\n2|3|Copying\r\n", &mut run));
        assert_eq!((run.total, run.steps.last().unwrap().as_str()), (3, "Copying"));
        assert!(follow("1|3|Getting ready\r\n2|3|Copying\r\n3|3|Ending\r\ndone\r\n", &mut run));
    }

    #[test]
    fn knows_what_a_second_installer_does() {
        let cfg = |installed: &str| Config { mode: Mode::Install, version: "0.2.0".into(), installed: installed.into(), params: "/D=C:\\R".into(), progress: "p.txt".into(), ..Config::update(None) };
        assert_eq!(["", "0.1.0", "0.2.0", "0.3.0"].map(|v| cfg(v).over()), [None, Some("Update"), Some("Repair"), Some("Downgrade")]);
        assert_eq!(cfg("").args(), "/S /PROGRESS=\"p.txt\" /D=C:\\R");
    }
}

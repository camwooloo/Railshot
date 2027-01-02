//! Brings games and projects that were made with Unreal Engine into a Railshot project: models, materials, levels and lights.
//!
//! There are two ways. A packaged game is read by `crates/unreal`, which needs nothing else. A project is opened by the person's
//! own Unreal Editor, which writes everything out (`unreal/export.py`), and `project.rs` brings that in.
//! Either way the work is done on a thread of its own, and what comes out are ordinary files of a Railshot project.

pub mod code;
pub mod inside;
pub mod make;
pub mod moves;
pub mod packed;
pub mod preview;
pub mod project;
pub mod tools;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glam::{EulerRot, Quat, Vec3};
use serde::Serialize;

use crate::scene::{Light, LightKind, Object, Rgb, Scene, Shape};

/// What to bring in.
#[derive(Clone)]
pub struct Order {
    /// The game's `.exe`, its folder, or a `.uproject`.
    pub source: PathBuf,
    /// The Railshot project that it goes into.
    pub root: PathBuf,
    /// Made from the game's program when left out.
    pub usmap: Option<PathBuf>,
    /// The engine's version, when it can't be told from the program.
    pub version: Option<(u32, u32)>,
    /// The editor to open a project with. Found by itself when left out.
    pub editor: Option<PathBuf>,
    /// For archives that the person has encrypted in their own project. It is never written down anywhere, nor told to AI tools.
    pub key: Option<String>,
    /// Names of levels. Empty for all.
    pub levels: Vec<String>,
    /// Nothing but the usmap, written here or beside the program.
    pub only_usmap: bool,
    pub to: Option<PathBuf>,
    /// Nothing but what the game does, written out for AI tools.
    pub only_code: bool,
    /// Only open it, to look through it and pick.
    pub look: bool,
    /// Only these things of a packaged game, as `inside` names them. Empty for all.
    pub assets: Vec<String>,
    /// Pictures aren't larger than this.
    pub picture: u32,
}

impl Order {
    pub fn new(source: PathBuf, root: PathBuf) -> Self {
        Self { source, root, usmap: None, version: None, editor: None, key: None, levels: vec![], only_usmap: false, to: None, only_code: false, look: false, assets: vec![], picture: 2048 }
    }
}

/// What has come across, and what hasn't.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Made {
    pub game: String,
    pub scenes: Vec<String>,
    pub models: Vec<String>,
    pub materials: usize,
    pub objects: usize,
    pub lights: usize,
    pub movements: usize,
    pub sounds: usize,
    pub pictures: usize,
    pub blueprints: usize,
    /// What was written out for AI tools.
    pub code: Option<code::Code>,
    /// The models that were made of each of Unreal's.
    #[serde(skip)]
    pub names: BTreeMap<String, Vec<String>>,
    pub notes: Vec<String>,
}

pub const STOPPED: &str = "stopped";

/// How far the work is. The page shows it, and can ask it to stop.
#[derive(Clone, Default)]
pub struct Progress {
    now: Arc<Mutex<Now>>,
    /// Which part of the whole work this is about, when it isn't all of it.
    of: Option<(f32, f32)>,
}

#[derive(Default)]
struct Now {
    words: String,
    part: f32,
    stop: bool,
    /// What was begun so far, and when. The last one is going on.
    steps: Vec<(&'static str, Instant)>,
    /// For whoever has to find out what went wrong.
    log: String,
}

/// What the page shows of work that is going on.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub words: String,
    pub part: f32,
    /// Each step with the seconds that it took, or has taken until now.
    pub steps: Vec<(&'static str, f32)>,
}

impl Progress {
    fn lock(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// The same for one part of the work, which counts from 0 to 1 for itself.
    pub fn part(&self, from: f32, to: f32) -> Self {
        let (low, high) = self.of.unwrap_or((0.0, 1.0));
        Self { now: self.now.clone(), of: Some((low + (high - low) * from, low + (high - low) * to)) }
    }
    /// Begins the next step of the work.
    pub fn step(&self, name: &'static str) {
        let mut p = self.lock();
        if p.steps.last().is_none_or(|s| s.0 != name) {
            p.steps.push((name, Instant::now()));
        }
    }
    /// Says what is being done. An error means that the person wants it to stop.
    pub fn say(&self, text: impl Into<String>, part: f32) -> Result<(), String> {
        let mut p = self.lock();
        if p.stop {
            return Err(STOPPED.into());
        }
        let (from, to) = self.of.unwrap_or((0.0, 1.0));
        (p.words, p.part) = (text.into(), from + (to - from) * part.clamp(0.0, 1.0));
        Ok(())
    }
    pub fn now(&self) -> Shown {
        let p = self.lock();
        let end = |i: usize| p.steps.get(i + 1).map_or_else(Instant::now, |s| s.1);
        Shown { words: p.words.clone(), part: p.part, steps: p.steps.iter().enumerate().map(|(i, s)| (s.0, end(i).duration_since(s.1).as_secs_f32())).collect() }
    }
    pub fn log(&self, text: String) {
        self.lock().log += &text;
    }
    pub fn stop(&self) {
        self.lock().stop = true;
    }
}

pub enum Outcome {
    Game(Made),
    Usmap(packed::Written),
    Code(code::Code, Vec<String>),
    /// It is open now, to look through and to pick from.
    Inside(Box<inside::Inside>),
}

/// Work that goes on in the background.
pub struct Job {
    pub progress: Progress,
    answer: std::sync::mpsc::Receiver<Result<Outcome, String>>,
    #[cfg(test)]
    _kept: Option<std::sync::mpsc::Sender<Result<Outcome, String>>>,
}

impl Job {
    pub fn start(order: Order) -> Self {
        Self::run(move |own| if order.only_usmap {
            packed::usmap(&order.source, order.to.as_deref(), own).map(Outcome::Usmap)
        } else if order.only_code {
            only_code(&order, own).map(|(c, notes)| Outcome::Code(c, notes))
        } else if order.look {
            inside::open(&order, own).map(|i| Outcome::Inside(Box::new(i)))
        } else {
            run(&order, own).map(Outcome::Game)
        })
    }
    /// Everything that helps to find out what went wrong, as text to pass on.
    pub fn report(&self, source: &std::path::Path) -> String {
        let (steps, log) = (self.progress.now().steps, self.progress.lock().log.clone());
        let mut out = format!("Railshot {}, {}\n", env!("CARGO_PKG_VERSION"), source.file_name().unwrap_or_default().to_string_lossy());
        for (name, size) in railshot_unreal::archive::archives(source).into_iter().take(40) {
            out += &format!("{name}: {} MB\n", size >> 20);
        }
        out + &steps.iter().map(|(n, s)| format!("{n}: {s:.1} s\n")).collect::<String>() + &log
    }
    /// Any other work on a thread of its own.
    pub fn run(work: impl FnOnce(&Progress) -> Result<Outcome, String> + Send + 'static) -> Self {
        let (send, answer) = std::sync::mpsc::channel();
        let progress = Progress::default();
        let own = progress.clone();
        std::thread::spawn(move || {
            // A damaged file must never take the whole program down.
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&own)));
            let _ = send.send(done.unwrap_or_else(|_| Err("something in these files is damaged in a way that Railshot doesn't expect".into())));
        });
        Self { progress, answer, #[cfg(test)] _kept: None }
    }
    /// What came of it, once.
    pub fn answer(&self) -> Option<Result<Outcome, String>> {
        match self.answer.try_recv() {
            Ok(a) => Some(a),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err("the work was cut off".into())),
        }
    }
    /// Work that never ends, for pictures of the page.
    #[cfg(test)]
    pub fn pretend(words: &str, part: f32) -> Self {
        let (send, answer) = std::sync::mpsc::channel();
        let progress = Progress::default();
        for s in ["Reading the game's program", "Finding its types", "Levels", "Blueprints and tables", "Models", "Materials"] {
            progress.step(s);
        }
        let _ = progress.say(words, part);
        Self { progress, answer, _kept: Some(send) }
    }
}

pub(crate) fn is_project(order: &Order) -> bool {
    order.source.extension().is_some_and(|e| e.eq_ignore_ascii_case("uproject"))
}

/// What the game does, without its levels and models. A project needs no Unreal Editor for this, but then only its C++ is there.
pub fn only_code(order: &Order, progress: &Progress) -> Result<(code::Code, Vec<String>), String> {
    if !is_project(order) {
        return packed::only_code(order, progress);
    }
    let game = make::called(&order.source.display().to_string().replace('\\', "/"));
    let mut notes = vec!["The Blueprints of a project come along when the whole project is brought in, because only Unreal can open them".into()];
    let code = code::write(&order.root, &game, &order.source, &[], None, &mut notes, progress)?;
    if code.source.is_none() {
        return Err("this project has no C++. Bring in the whole project, and its Blueprints come along as text".into());
    }
    Ok((code, notes))
}

pub fn run(order: &Order, progress: &Progress) -> Result<Made, String> {
    if is_project(order) {
        return project::bring(order, progress);
    }
    packed::bring(order, progress)
}

/// The engine's version as people write it: `5.4`, `5.4.2` or `UE 4.27`.
pub fn version(text: &str) -> Result<(u32, u32), String> {
    let digits = text.trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut parts = digits.split('.').map(|p| p.trim().parse::<u32>());
    match (parts.next(), parts.next()) {
        (Some(Ok(a @ 4..=5)), Some(Ok(b))) if b < 40 => Ok((a, b)),
        _ => Err(format!("'{text}' is not a version of Unreal, such as 5.4 or 4.27")),
    }
}

/// Unreal counts in centimetres with Z up. Exchanging two axes also turns its left hand into our right one.
pub fn place(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[2] as f32, v[1] as f32) * 0.01
}
pub fn turn(q: [f64; 4]) -> Quat {
    let q = Quat::from_xyzw(-q[0] as f32, -q[2] as f32, -q[1] as f32, q[3] as f32);
    if q.length_squared() > 1e-6 { q.normalize() } else { Quat::IDENTITY }
}
pub fn sizes(s: [f64; 3]) -> Vec3 {
    Vec3::new(s[0] as f32, s[2] as f32, s[1] as f32)
}

/// Objects can't have sizes below zero. A thing that is turned inside out is a mirrored model with another turn.
/// Returns the turn, the plain size, and whether the model has to be mirrored from left to right.
pub fn upright(turn: Quat, size: Vec3) -> (Quat, Vec3, bool) {
    let below = size.to_array().map(|v| v < 0.0);
    let mirrored = below.iter().filter(|b| **b).count() % 2 == 1;
    // With X mirrored in the model, an even number is left, and that is half a turn.
    let left = [below[0] != mirrored, below[1], below[2]];
    let half = match left {
        [false, true, true] => Quat::from_rotation_x(std::f32::consts::PI),
        [true, false, true] => Quat::from_rotation_y(std::f32::consts::PI),
        [true, true, false] => Quat::from_rotation_z(std::f32::consts::PI),
        _ => Quat::IDENTITY,
    };
    (turn * half, size.abs(), mirrored)
}

/// The angles of a turn, as objects have them.
pub fn angles(q: Quat) -> [f32; 3] {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    [x, y, z].map(|v| {
        let d = (v.to_degrees() * 1000.0).round() / 1000.0;
        if d == 0.0 { 0.0 } else { d }
    })
}

/// A lamp as it comes out of Unreal, in our measures.
pub struct Lamp {
    pub name: String,
    pub sun: bool,
    pub cone: bool,
    pub at: Vec3,
    /// The way that it shines.
    pub way: Vec3,
    pub color: Rgb,
    pub strength: f32,
    pub reach: f32,
    pub angle: f32,
    pub shadows: bool,
}

const FAR: f32 = 9_900.0;

/// Puts the lamps into a scene, and gives it a sky and air that fit them.
pub fn light(scene: &mut Scene, lamps: Vec<Lamp>, notes: &mut Vec<String>) -> usize {
    let mut suns: Vec<&Lamp> = lamps.iter().filter(|l| l.sun).collect();
    suns.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let style = |name: &str| crate::look::built_in().into_iter().find(|s| s.name == name).map(|s| s.environment).unwrap_or_default();
    let others = lamps.iter().filter(|l| !l.sun).count();
    scene.environment = style(if suns.is_empty() && others > 0 { "dark-hall" } else { "realistic-day" });
    if let Some(s) = suns.first() {
        let e = &mut scene.environment;
        // Older projects give the sun about 3, and newer ones up to 100000 lux.
        e.sun_strength = if s.strength > 200.0 { (s.strength / 15_000.0).clamp(0.15, 6.0) } else { (s.strength * 1.6).clamp(0.05, 10.0) };
        e.sun_color = s.color;
        let from = -s.way;
        e.sun_turn = (-from.x).atan2(-from.z).to_degrees();
        e.sun_height = from.y.clamp(-1.0, 1.0).asin().to_degrees().clamp(-10.0, 90.0);
        if suns.len() > 1 {
            notes.push(format!("{}: only the strongest of its {} suns came across", scene.name, suns.len()));
        }
    }
    let mut count = suns.len().min(1);
    for l in lamps.iter().filter(|l| !l.sun && l.strength > 0.0) {
        // Ours shine along their own "down".
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, l.way.normalize_or(Vec3::NEG_Y));
        scene.add(Object {
            name: l.name.clone(),
            shape: Shape::Sphere,
            position: l.at.clamp(Vec3::splat(-FAR), Vec3::splat(FAR)).to_array(),
            rotation: angles(turn),
            size: [0.1; 3],
            solid: false,
            visible: false,
            light: Some(Light {
                kind: if l.cone { LightKind::Spot } else { LightKind::Point },
                color: l.color,
                intensity: l.strength.clamp(0.0, 5_000.0),
                range: l.reach.clamp(0.1, 1000.0),
                angle: l.angle.clamp(5.0, 160.0),
                shadows: l.shadows,
                ..Default::default()
            }),
            ..Default::default()
        });
        count += 1;
    }
    count
}

/// A name for files: only what `plain_name` allows, and never longer.
pub fn file_name(game: &str, name: &str) -> String {
    let mut out = crate::surface::tidy_name(&format!("{game}-{name}"));
    out.truncate(56);
    out.trim_end_matches('-').to_string()
}

/// Gives every source a name of its own, also when two are called the same.
#[derive(Default)]
pub struct Names {
    taken: BTreeMap<String, String>,
}

/// Which name each thing of a game got, for the next time that something of it is brought in.
fn names_file(root: &Path, game: &str) -> PathBuf {
    root.join("unreal").join(file_name(game, "")).join("names.json")
}
type Kept = BTreeMap<String, BTreeMap<String, String>>;

fn kept_names(root: &Path, game: &str) -> Kept {
    std::fs::read(names_file(root, game)).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

impl Names {
    /// Those that were given before. `part` is the folder that they stand for.
    pub fn open(root: &Path, game: &str, part: &str) -> Self {
        Self { taken: kept_names(root, game).remove(part).unwrap_or_default() }
    }
    pub fn keep(&self, root: &Path, game: &str, part: &str) -> Result<(), String> {
        let file = names_file(root, game);
        let mut all = kept_names(root, game);
        all.insert(part.into(), self.taken.clone());
        let text = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(file.parent().unwrap_or(root)).and_then(|()| std::fs::write(&file, text)).map_err(|e| format!("{} could not be written: {e}", file.display()))
    }
    pub fn of(&mut self, game: &str, name: &str, source: &str) -> String {
        let base = file_name(game, name);
        for n in 1.. {
            let name = if n == 1 { base.clone() } else { format!("{base}-{n}") };
            match self.taken.get(&name) {
                Some(s) if s != source => continue,
                _ => {
                    self.taken.insert(name.clone(), source.into());
                    return name;
                }
            }
        }
        base
    }
}

/// Saves a scene under a name that is still free, since the person may have worked on an earlier one.
pub fn keep(root: &Path, name: &str, scene: &Scene) -> Result<String, String> {
    scene.check()?;
    let folder = root.join("scenes");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = |n: &str| folder.join(format!("{n}.json"));
    let free = std::iter::once(name.to_string()).chain((2..).map(|i| format!("{name}-{i}"))).find(|n| !file(n).exists()).unwrap_or_else(|| name.into());
    scene.save(&file(&free))?;
    Ok(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_turned_inside_out_stay_where_they_are() {
        let q = Quat::from_euler(EulerRot::YXZ, 0.4, 0.9, -1.3);
        for s in 0..8 {
            let size = Vec3::from([1.0, 2.0, 3.0].map(|v: f32| v)) * Vec3::new(if s & 1 != 0 { -1.0 } else { 1.0 }, if s & 2 != 0 { -1.0 } else { 1.0 }, if s & 4 != 0 { -1.0 } else { 1.0 });
            let (turn, plain, mirrored) = upright(q, size);
            assert!(plain.min_element() > 0.0);
            let v = Vec3::new(0.3, -0.7, 0.2);
            let model = if mirrored { Vec3::new(-v.x, v.y, v.z) } else { v };
            assert!((q * (size * v)).abs_diff_eq(turn * (plain * model), 1e-4), "{size}");
        }
    }

    #[test]
    fn turns_come_across() {
        // A yaw in Unreal goes from X to Y, which is from our X to our Z.
        let s = railshot_unreal::level::Spot::new([0.0; 3], [0.0, 90.0, 0.0], [1.0; 3]);
        assert!((turn(s.turn) * Vec3::X).abs_diff_eq(Vec3::Z, 1e-5));
        for angles in [[10.0, 20.0, 30.0], [-50.0, 140.0, 80.0]] {
            let s = railshot_unreal::level::Spot::new([0.0; 3], angles, [1.0; 3]);
            let v = [0.3, -0.5, 0.8];
            let there = place(railshot_unreal::level::turned(s.turn, v));
            assert!((turn(s.turn) * place(v)).abs_diff_eq(there, 1e-5));
        }
    }

    #[test]
    fn two_things_of_one_name_get_two_files() {
        let mut n = Names::default();
        assert_eq!(n.of("My Game", "SM_Wall", "a"), "my-game-sm-wall");
        assert_eq!(n.of("My Game", "SM_Wall", "b"), "my-game-sm-wall-2");
        assert_eq!(n.of("My Game", "SM_Wall", "a"), "my-game-sm-wall");
    }
}

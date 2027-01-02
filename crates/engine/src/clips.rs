//! Short clips of what AI tools have changed in a game: how it was, a wipe across the picture, and how it is now.
//!
//! When an AI tool saves a scene, the engine only writes down an order (`order`): the scene before and after. A program of
//! its own, `railshot --film-clips`, films it in the background when the person neither plays nor needs the PC, so that
//! no game that runs is ever slowed down by it. Filming is in `app/clips.rs`, the finished clips in `railshot_front::clips`.

pub mod video;
pub mod words;

use crate::assets::Library;
use crate::cutscene::{Cutscene, Shot, Way};
use crate::runs;
use crate::scene::{Object, Scene, Shape};
use crate::world::{PLAYER, World};
use glam::{Quat, Vec3};
use railshot_front::clips as done;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Size and frames a second of the video.
pub const SIZE: (u32, u32) = (1280, 720);
pub const RATE: u32 = 30;
/// An AI tool often saves several times in a row. All of that becomes one clip, filmed when it has been quiet for so long.
const QUIET: u64 = 45_000;
/// How long the helper waits for the person to finish playing. Later ones are filmed when the next engine starts.
const PATIENCE: Duration = Duration::from_secs(20 * 60);
pub const ORDER: &str = "order.json";
const BEFORE: &str = "before.json";
const AFTER: &str = "after.json";
pub const PROBLEM: &str = "problem.txt";
/// The name of the cutscene that holds the camera.
pub const CAMERA: &str = "railshot-clip";

/// When the picture changes from before to after, and how long everything is.
pub const WIPE: (f32, f32) = (1.7, 2.3);
pub const LONG: f32 = 4.6;
pub const LONG_NEW: f32 = 4.0;
/// The longest clip of a game being played.
const LONGEST: f32 = 20.0;

/// What is to be filmed. The scenes lie beside it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    /// In the words of the AI tool, or empty.
    pub title: String,
    pub scene: String,
    pub by: String,
    pub time: u64,
    /// Somebody waits for it.
    pub now: bool,
    pub before: bool,
    /// Characters as they were before, by their full names. Nothing for those that are new.
    pub people: BTreeMap<String, Option<String>>,
    /// Where the AI tool looked from: the eye and a point that it looked at.
    pub view: Option<([f32; 3], [f32; 3])>,
    /// A camera that was asked for.
    pub camera: Option<([f32; 3], [f32; 3])>,
    /// Show this object.
    pub object: Option<u32>,
    pub cutscene: Option<String>,
    /// Film the game while it is played, in these steps.
    pub play: Vec<Move>,
    /// How often it was begun.
    pub tries: u32,
}

/// What the player does in a clip for a while.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    pub seconds: f32,
    pub forward: f32,
    pub right: f32,
    pub run: bool,
    pub jump: bool,
    /// Look there at once, in degrees.
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    /// Turn on the way, in degrees a second.
    pub turn: f32,
    pub tilt: f32,
    /// Keys and actions to hold, as in walk.
    pub keys: Vec<String>,
    /// An element of an open menu to press first.
    pub press: Option<String>,
    /// Luau to run first.
    pub code: Option<String>,
}

pub fn moves(v: &serde_json::Value) -> Result<Vec<Move>, String> {
    if v.is_null() {
        return Ok(vec![]);
    }
    let all: Vec<Move> = serde_json::from_value(v.clone()).map_err(|e| format!("'play': {e}"))?;
    let fine = all.iter().all(|m| [m.seconds, m.forward, m.right, m.turn, m.tilt].iter().chain(&m.yaw).chain(&m.pitch).all(|v| v.is_finite()) && m.seconds >= 0.0);
    let long: f32 = all.iter().map(|m| m.seconds).sum();
    if !fine || !(0.5..=LONGEST).contains(&long) {
        return Err(format!("the steps of 'play' have to take between 0.5 and {LONGEST} seconds together"));
    }
    Ok(all)
}

/// How things differ for somebody who looks at them.
#[derive(Default, Debug, PartialEq)]
pub struct Changes {
    pub added: Vec<u32>,
    pub removed: Vec<u32>,
    pub changed: Vec<u32>,
    pub look: bool,
    pub land: bool,
}

impl Changes {
    pub fn any(&self) -> bool {
        self.things() || self.look || self.land
    }
    pub fn things(&self) -> bool {
        !(self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty())
    }
}

/// An object without everything that can't be seen.
fn looks(o: &Object) -> Object {
    Object { name: String::new(), script: None, data: Default::default(), solid: false, dynamic: false, locked: false, ..o.clone() }
}
/// Whether there is anything to see of it.
fn shows(o: &Object) -> bool {
    o.visible && (o.shape != Shape::None || o.light.is_some() || o.effect.is_some())
}

/// `people` are the characters that have changed.
pub fn compare(before: &Scene, after: &Scene, people: &BTreeMap<String, Option<String>>) -> Changes {
    let mut c = Changes { look: before.environment != after.environment, land: before.land != after.land, ..Default::default() };
    let old: std::collections::HashMap<u32, &Object> = before.objects.iter().filter(|o| shows(o)).map(|o| (o.id, o)).collect();
    let mut there = HashSet::new();
    for o in after.objects.iter().filter(|o| shows(o)) {
        there.insert(o.id);
        match old.get(&o.id) {
            None => c.added.push(o.id),
            Some(b) if *b != o && looks(b) != looks(o) || o.model.as_ref().is_some_and(|m| people.contains_key(m)) => c.changed.push(o.id),
            _ => {}
        }
    }
    c.removed = before.objects.iter().filter(|o| shows(o) && !there.contains(&o.id)).map(|o| o.id).collect();
    c
}

/// What is new, in plain words, when the AI tool hasn't said it.
pub fn title(before: Option<&Scene>, after: &Scene, c: &Changes) -> String {
    let Some(before) = before else { return format!("New: {}", after.name) };
    let name = |s: &Scene, ids: &[u32]| {
        // Numbers at the end only tell copies apart.
        let first = ids.iter().filter_map(|i| s.get(*i)).map(|o| o.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ')).find(|n| !n.is_empty());
        let first = first.unwrap_or("something").to_string();
        if ids.len() > 1 { format!("{first} and {} more", ids.len() - 1) } else { first }
    };
    if !c.added.is_empty() {
        format!("Added {}", name(after, &c.added))
    } else if !c.changed.is_empty() {
        format!("Changed {}", name(after, &c.changed))
    } else if !c.removed.is_empty() {
        format!("Removed {}", name(before, &c.removed))
    } else if c.land {
        format!("New land in {}", after.name)
    } else {
        format!("A new look for {}", after.name)
    }
}

/// The orders of a project that are not filmed yet, the oldest first.
pub fn waiting(root: &Path) -> Vec<(PathBuf, Order)> {
    let folders = std::fs::read_dir(done::folder(root)).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<(PathBuf, Order)> = folders
        .filter(|f| !f.join(PROBLEM).exists())
        .filter_map(|f| {
            let o = serde_json::from_str(&std::fs::read_to_string(f.join(ORDER)).ok()?).ok()?;
            Some((f, o))
        })
        .collect();
    all.sort_by_key(|(f, o): &(PathBuf, Order)| (!o.now, o.time, f.clone()));
    all
}

/// The next one that may be filmed at this moment.
pub fn next(root: &Path) -> Option<(PathBuf, Order)> {
    let free = free();
    waiting(root).into_iter().find(|(_, o)| o.now || free && runs::clock().saturating_sub(o.time) >= QUIET)
}

/// Nobody plays, and nobody needs the PC.
pub fn free() -> bool {
    !runs::measuring() && !crate::pc::Load::now().is_some_and(|l| l.in_use) && !runs::running().iter().any(|e| e.open && e.playing)
}

/// Write down what is to be filmed, and see to it that somebody does. Gives back the folder of the clip.
/// A clip of the same scene that isn't filmed yet goes on, from how things were before that one.
pub fn order(root: &Path, mut o: Order, before: Option<&Scene>, after: &Scene) -> Result<PathBuf, String> {
    o.time = runs::clock();
    let same = waiting(root).into_iter().find(|(_, w)| !o.now && !w.now && w.scene == o.scene);
    let folder = match &same {
        Some((f, old)) => {
            o.before = old.before;
            if o.title.is_empty() {
                o.title.clone_from(&old.title);
            }
            // The oldest state of each character counts.
            o.people.extend(old.people.clone());
            f.clone()
        }
        None => {
            o.before = before.is_some();
            let all = done::folder(root);
            let name: String = o.scene.chars().take(40).collect();
            let f = (0..1000).map(|i| all.join(format!("{}-{name}", o.time + i))).find(|f| !f.exists()).ok_or("there are too many clips")?;
            std::fs::create_dir_all(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            if let Some(b) = before {
                b.save(&f.join(BEFORE))?;
            }
            f
        }
    };
    after.save(&folder.join(AFTER))?;
    // Last, because the helper looks for this one.
    runs::write(&folder.join(ORDER), &o)?;
    call(root);
    Ok(folder)
}

pub fn scenes(folder: &Path, o: &Order) -> Result<(Option<Scene>, Scene), String> {
    let before = o.before.then(|| Scene::load(&folder.join(BEFORE))).transpose()?;
    Ok((before, Scene::load(&folder.join(AFTER))?))
}

/// Whether more was saved since this order was read.
pub fn newer(folder: &Path, o: &Order) -> bool {
    std::fs::read_to_string(folder.join(ORDER)).ok().and_then(|t| serde_json::from_str::<Order>(&t).ok()).is_some_and(|n| n.time != o.time)
}

/// The clip is there, so what it was made from can go.
pub fn finish(folder: &Path) {
    for f in [ORDER, BEFORE, AFTER] {
        let _ = std::fs::remove_file(folder.join(f));
        let _ = std::fs::remove_file(folder.join(f).with_extension("land"));
    }
}

/// Start the helper. If one is there already, the new one goes away by itself.
pub fn call(root: &Path) {
    // Tests are no Railshot that could film.
    if cfg!(test) {
        return;
    }
    let Ok(program) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(program);
    c.arg("--root").arg(root).args(["--film-clips", "--background", "--mute"]);
    c.current_dir(root).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    match railshot_front::pc::quiet(&mut c).spawn() {
        // Somebody has to hear that it has ended, or Linux keeps its entry.
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(e) => eprintln!("clips can't be filmed: {e}"),
    }
}

/// Before the helper loads anything: wait until there is something to film. False if there is nothing, or if the person is busy for too long.
pub fn wait(root: &Path, stop: impl Fn() -> bool) -> bool {
    let began = std::time::Instant::now();
    // The icon in the tray measures what the person does, and needs a moment to begin.
    let known = || !cfg!(windows) || crate::pc::Load::now().is_some() || began.elapsed() > Duration::from_secs(8);
    while began.elapsed() < PATIENCE && !stop() {
        if waiting(root).is_empty() {
            return false;
        }
        if next(root).is_some_and(|(_, o)| o.now || known()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

/// A thing that the camera should show.
struct Spot {
    id: u32,
    middle: Vec3,
    reach: f32,
    /// Where the front is, for somebody who has a face.
    front: Option<Vec3>,
}

fn spot(o: &Object, library: &Library) -> Spot {
    let reach = if o.shape == Shape::None { 0.6 * o.effect_size.max(1.0) } else { o.scale().length() * 0.5 };
    Spot { id: o.id, middle: o.pos() + if o.shape == Shape::None { Vec3::Y * o.effect_up } else { Vec3::ZERO }, reach, front: library.rig(o).map(|_| o.quat() * Vec3::Z) }
}

const FOV: f32 = 42.0;
/// No more than this around the middle of what has changed.
const AROUND: f32 = 24.0;

/// Where to look, and how far around that.
fn middle(spots: &[Spot]) -> (Vec3, f32) {
    let (low, high) = spots.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), s| (l.min(s.middle - s.reach * 0.7), h.max(s.middle + s.reach * 0.7)));
    ((low + high) * 0.5, (high - low).length() * 0.5)
}

/// The camera for a clip. `world` is how the scene is now.
pub fn camera(o: &Order, before: Option<&Scene>, after: &Scene, library: &Library, world: &World, seconds: f32) -> Cutscene {
    let cut = |camera| Cutscene { name: CAMERA.into(), seconds, bars: false, skip: false, camera, ..Default::default() };
    if let Some((eye, target)) = o.camera {
        return cut(drift(eye.into(), target.into(), 0.0, seconds));
    }
    if let Some(who) = after.objects.iter().find(|x| x.model.as_ref().is_some_and(|m| o.people.contains_key(m))) {
        // A portrait: all of them in the picture, from the front, and a little around them.
        let size = Vec3::from(who.size);
        let far = size.y.max(size.x * 0.7) * 0.5 * 1.2 / (FOV.to_radians() * 0.5).tan();
        let at = who.pos() + Vec3::Y * size.y * 0.01;
        let dir = Vec3::new(0.12, 0.1, 1.0).normalize();
        if before.is_some() {
            return cut(arc(at + dir * far, at, seconds, 0.9));
        }
        // Somebody new: first all of them, then their face and clothes from nearby.
        let mut shots = arc(at + dir * far, at, seconds * 0.5, 0.7);
        let face = who.pos() + Vec3::Y * size.y * 0.27;
        let mut near = arc(face + Vec3::new(-0.3, 0.05, 1.0).normalize() * far * 0.52, face, seconds * 0.5, 0.5);
        near.iter_mut().for_each(|s| s.at += seconds * 0.5);
        near[0].way = Way::Cut;
        shots.pop();
        shots.extend(near);
        return cut(shots);
    }
    let c = before.map(|b| compare(b, after, &o.people)).unwrap_or_default();
    let mut spots: Vec<Spot> = match o.object.and_then(|id| after.get(id)) {
        Some(one) => vec![spot(one, library)],
        None => {
            let now = c.added.iter().chain(&c.changed).filter_map(|i| after.get(*i));
            let gone = c.removed.iter().filter_map(|i| before?.get(*i));
            now.chain(gone).map(|o| spot(o, library)).collect()
        }
    };
    // A new floor or a hall is no thing to fly around, unless there is nothing else.
    if spots.iter().any(|s| s.reach < AROUND) {
        spots.retain(|s| s.reach < AROUND);
    }
    let usual = o.view.map(|(e, t)| (Vec3::from(e), Vec3::from(t)));
    let spawn = {
        let turn = Quat::from_rotation_y(after.spawn_yaw.to_radians());
        let eye = Vec3::from(after.spawn) + Vec3::Y * 1.7;
        (eye, eye + turn * Vec3::new(0.0, -0.4, -6.0))
    };
    if spots.is_empty() || spots.iter().all(|s| s.reach >= AROUND) {
        // All of the place has changed.
        let (eye, target) = usual.unwrap_or(spawn);
        let mut shots = drift(eye, target, 0.0, if before.is_none() && usual.is_some() { seconds * 0.5 } else { seconds });
        if before.is_none() && usual.is_some() {
            // First from where the AI tool looked at it, then as the player sees it.
            let mut second = drift(spawn.0, spawn.1, seconds * 0.5, seconds);
            second[0].way = Way::Cut;
            shots.extend(second);
        }
        return cut(shots);
    }
    // Where most of it is, when it is spread out.
    let all = middle(&spots);
    if all.1 > AROUND {
        let near = |s: &Spot| spots.iter().filter(|p| p.middle.distance(s.middle) < AROUND * 0.7).count();
        // Each with each would take long for a whole wood.
        let every = spots.len().div_ceil(200);
        let best = spots.iter().step_by(every).max_by_key(|s| near(s)).map_or(all.0, |s| s.middle);
        spots.retain(|s| s.middle.distance(best) < AROUND * 0.7);
    }
    let (at, around) = middle(&spots);
    let (eye, target) = place(&spots, at, around, usual.map_or(spawn.0, |u| u.0), world);
    cut(arc(eye, target, seconds, 0.3))
}

/// The best place to see these from: near, with nothing before them, and in front of faces.
fn place(spots: &[Spot], at: Vec3, around: f32, side: Vec3, world: &World) -> (Vec3, Vec3) {
    let far = (around / (FOV.to_radians() * 0.5).sin() * 1.05).max(2.4);
    let own: HashSet<u128> = spots.iter().map(|s| s.id as u128).collect();
    let side = (side - at).with_y(0.0).normalize_or(Vec3::Z);
    let front = spots.iter().filter_map(|s| s.front).sum::<Vec3>().with_y(0.0).normalize_or_zero();
    let few = spots.len().div_ceil(12);
    let mut best = (f32::MIN, at + Vec3::new(0.0, far * 0.4, far));
    // Large things are best seen from the ground, as a player would: that is where grass and mist are, and what makes them tall.
    let large = around > 5.0;
    for pitch in [0.0f32, 14.0, 27.0].into_iter().skip(!large as usize) {
        for i in 0..16 {
            let yaw = i as f32 / 16.0 * std::f32::consts::TAU;
            let mut dir = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch.to_radians()) * Vec3::Z;
            let mut far = far;
            if pitch == 0.0 {
                let stand = at + dir * far * 0.8;
                let Some(floor) = world.ray(stand, Vec3::NEG_Y, 100.0, |who| who == PLAYER || own.contains(&who)) else { continue };
                let way = stand + Vec3::NEG_Y * (floor.distance - 2.2) - at;
                (dir, far) = (way.normalize_or(dir), way.length());
            }
            // Not through walls: nearer if something is in the way.
            let free = world.ray(at, dir, far + 0.4, |who| who == PLAYER || own.contains(&who)).map_or(far, |h| h.distance - 0.4);
            let eye = at + dir * free.max(0.5);
            let seen = spots.iter().step_by(few).filter(|s| {
                let way = s.middle - eye;
                let hit = world.ray(eye, way, way.length(), |who| who == PLAYER || own.contains(&who));
                hit.is_none_or(|h| h.distance > way.length() - s.reach.min(way.length() * 0.5))
            });
            let seen = seen.count() as f32 / spots.iter().step_by(few).count() as f32;
            let flat = dir.with_y(0.0).normalize_or_zero();
            let score = seen * 3.0 + (free / far).min(1.0) * 2.0 + flat.dot(side) * if large { 0.6 } else { 0.3 } + flat.dot(front) * 0.9 + if pitch == 0.0 { 0.5 } else if pitch > 20.0 { -0.1 } else { 0.0 };
            if score > best.0 {
                best = (score, eye);
            }
        }
    }
    (best.1, at)
}

/// Slowly around what there is to see, by `turn` in all, and a little nearer.
fn arc(eye: Vec3, target: Vec3, seconds: f32, turn: f32) -> Vec<Shot> {
    let way = eye - target;
    let at = |part: f32| target + Quat::from_rotation_y((part - 0.5) * turn) * way * (1.06 - 0.12 * part);
    (0..=4).map(|i| i as f32 / 4.0).map(|t| Shot { at: t * seconds, eye: at(t).into(), target: target.into(), fov: FOV, way: Way::Straight, ..Default::default() }).collect()
}

/// Slowly forwards, for a view of a whole place.
fn drift(eye: Vec3, target: Vec3, from: f32, to: f32) -> Vec<Shot> {
    let way = target - eye;
    let by = way.normalize_or_zero() * (way.length() * 0.12).min(0.9);
    [(from, Vec3::ZERO), (to, by)].map(|(at, by)| Shot { at, eye: (eye + by).into(), target: target.into(), fov: 50.0, way: Way::Straight, ..Default::default() }).into()
}

/// A character that stands in no scene gets a dark room of their own, as on the pages of the program.
pub fn stage(people: &str, size: Vec3) -> Scene {
    use crate::scene::{Environment, Light, Material, Rgb};
    let back = Rgb::hex(0x66636d);
    let floor = Object { id: 1, name: "Ground".into(), shape: Shape::Cylinder, material: Material::Plain, tint: Some(Rgb::hex(0x565456)), position: [0.0, -0.03, 0.0], size: [5.0, 0.06, 5.0], solid: true, ..Default::default() };
    let body = Object { id: 2, name: railshot_front::pc::title(people.strip_prefix(crate::character::PREFIX).unwrap_or(people)), shape: Shape::Model, model: Some(people.into()),
        position: [0.0, size.y * 0.5, 0.0], size: size.into(), ..Default::default() };
    let rim = Light { color: Rgb::hex(0xffb27a), intensity: 6.0, range: 8.0, bounce: false, ..Default::default() };
    let rim = Object { id: 3, name: "Rim".into(), shape: Shape::None, position: [-1.4, size.y * 1.2, -2.4], light: Some(rim), ..Default::default() };
    let environment = Environment {
        sky_strength: 0.9, sky_top: back, sky_horizon: back, sky_ground: back, sun_strength: 3.2, sun_color: Rgb::hex(0xfff3e6), sun_turn: 150.0, sun_height: 42.0, sun_softness: 2.0,
        haze: 0.0, mist_density: 0.0, dust: 0.0, adapt: 0.0, weathering: 0.0, ambient: Rgb::hex(0xfff8f0), figure_light: 0.6, tone: crate::look::Tone::Neutral, vignette: 0.35, bloom: 0.12,
        ..Default::default()
    };
    Scene { name: body.name.clone(), spawn: [0.0, 0.05, 4.0], environment, objects: vec![floor, body, rim], ..Default::default() }
}

/// `b` comes in over `a` from the left, with a bright line between them. `part` goes from 0 to 1.
pub fn wipe(a: &mut [u8], b: &[u8], width: usize, part: f32) {
    let soft = part * part * (3.0 - 2.0 * part);
    let edge = (soft * (width as f32 + 8.0)) as usize;
    for (a, b) in a.chunks_exact_mut(width * 4).zip(b.chunks_exact(width * 4)) {
        let to = edge.saturating_sub(4).min(width);
        a[..to * 4].copy_from_slice(&b[..to * 4]);
        a[to * 4..edge.min(width) * 4].fill(255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(id: u32, x: f32, size: f32) -> Object {
        Object { id, name: format!("Crate {id}"), shape: Shape::Box, solid: true, position: [x, size * 0.5, 0.0], size: [size; 3], ..Default::default() }
    }
    fn scene(objects: Vec<Object>) -> Scene {
        let mut all = vec![Object { id: 100, name: "Ground".into(), shape: Shape::Box, solid: true, position: [0.0, -0.5, 0.0], size: [200.0, 1.0, 200.0], ..Default::default() }];
        all.extend(objects);
        Scene { name: "Yard".into(), objects: all, ..Default::default() }
    }

    #[test]
    fn only_what_can_be_seen_counts() {
        let old = scene(vec![thing(1, 0.0, 1.0), thing(2, 3.0, 1.0)]);
        let mut new = old.clone();
        new.objects[1].script = Some("coin".into());
        new.objects[1].name = "Coin".into();
        new.player.walk_speed += 1.0;
        let none = BTreeMap::new();
        assert!(!compare(&old, &new, &none).any());
        new.objects[1].position[1] += 1.0;
        new.objects.remove(2);
        new.objects.extend([thing(7, 5.0, 1.0), thing(8, 6.0, 1.0)]);
        new.objects.push(Object { visible: false, ..thing(9, 0.0, 1.0) });
        let c = compare(&old, &new, &none);
        assert_eq!((&c.added[..], &c.changed[..], &c.removed[..]), (&[7, 8][..], &[1][..], &[2][..]));
        assert_eq!(title(Some(&old), &new, &c), "Added Crate and 1 more");
        assert_eq!(title(None, &new, &c), "New: Yard");
        let mut dark = old.clone();
        dark.environment.exposure *= 0.5;
        assert_eq!(title(Some(&old), &dark, &compare(&old, &dark, &none)), "A new look for Yard");
    }

    #[test]
    fn the_camera_sees_what_is_new_past_a_wall() {
        // The wall stands between the thing and where the AI tool was.
        let wall = Object { id: 50, name: "Wall".into(), shape: Shape::Box, solid: true, position: [0.0, 4.0, 3.0], size: [30.0, 8.0, 0.4], ..Default::default() };
        let old = scene(vec![wall]);
        let mut new = old.clone();
        new.objects.push(thing(1, 0.0, 1.0));
        let world = World::new(&new, Default::default());
        let mut world = world;
        world.physics.step();
        let o = Order { view: Some(([0.0, 2.0, 12.0], [0.0, 0.0, 0.0])), ..Default::default() };
        let cut = camera(&o, Some(&old), &new, &Library::default(), &world, LONG);
        cut.check().unwrap();
        for s in &cut.camera {
            assert!(s.eye[2] < 2.9 && s.eye[1] > 0.3, "{s:?}");
            let way = Vec3::from(s.eye).distance(Vec3::new(0.0, 0.5, 0.0));
            assert!((1.5..8.0).contains(&way), "{way}");
        }
    }

    #[test]
    fn large_things_are_seen_from_the_ground() {
        let old = scene(vec![]);
        let mut new = old.clone();
        new.objects.push(thing(1, 0.0, 16.0));
        let mut world = World::new(&new, Default::default());
        world.physics.step();
        let cut = camera(&Order::default(), Some(&old), &new, &Library::default(), &world, LONG);
        for s in &cut.camera {
            assert!((0.9..3.5).contains(&s.eye[1]), "{s:?}");
            assert!(Vec3::from(s.eye).with_y(0.0).length() > 14.0, "{s:?}");
        }
    }

    #[test]
    fn orders_of_one_scene_become_one_clip() {
        let root = std::env::temp_dir().join(format!("railshot-orders-{}", std::process::id()));
        let (a, b, c) = (scene(vec![]), scene(vec![thing(1, 0.0, 1.0)]), scene(vec![thing(1, 0.0, 1.0), thing(2, 2.0, 1.0)]));
        let o = Order { scene: "yard".into(), title: "A crate".into(), ..Default::default() };
        let first = order(&root, o.clone(), Some(&a), &b).unwrap();
        let second = order(&root, Order { title: String::new(), ..o.clone() }, Some(&b), &c).unwrap();
        assert_eq!(first, second);
        let all = waiting(&root);
        assert_eq!((all.len(), all[0].1.title.as_str()), (1, "A crate"));
        let (before, after) = scenes(&all[0].0, &all[0].1).unwrap();
        assert!(before.unwrap() == a && after == c, "from the first to the last");
        // One that somebody waits for stands alone, and comes first.
        let third = order(&root, Order { now: true, ..o }, None, &c).unwrap();
        assert!(third != first && waiting(&root)[0].0 == third && next(&root).unwrap().0 == third);
        assert!(done::list(&root).is_empty());
        finish(&third);
        assert_eq!(waiting(&root).len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_wipe_begins_and_ends_clean() {
        let (old, new) = (vec![10u8; 16 * 4 * 2], vec![200u8; 16 * 4 * 2]);
        let at = |t: f32| { let mut a = old.clone(); wipe(&mut a, &new, 16, t); a };
        assert!(at(0.0) == old && at(1.0) == new);
        let half = at(0.5);
        assert!(half[0] == 200 && half[16 * 4 - 1] == 10 && half.contains(&255));
    }

    #[test]
    fn steps_of_a_game_are_checked() {
        let go = |v| moves(&v);
        assert!(go(serde_json::Value::Null).unwrap().is_empty());
        assert_eq!(go(serde_json::json!([{ "seconds": 2, "forward": 1, "run": true }])).unwrap()[0].forward, 1.0);
        assert!(go(serde_json::json!([{ "seconds": 60 }])).is_err() && go(serde_json::json!([])).is_err() && go(serde_json::json!([{ "second": 1 }])).is_err());
    }
}

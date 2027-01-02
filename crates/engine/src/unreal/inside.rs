//! Looking into a packaged game: what is in it, with pictures, to pick from. The game stays open on a thread of its own.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use image::RgbaImage;
use kira::sound::static_sound::StaticSoundData;
use railshot_unreal::project::{Place, Project};
use serde::{Deserialize, Serialize};

use super::make::{Solid, Source, show};
use super::packed::{self, Packed};
use super::preview::{self, Paint};
use super::{Job, Order, Outcome, Progress};
use crate::assets::Model;
use crate::rig::{Place as BonePlace, Raw};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Model,
    Character,
    Animation,
    Material,
    Picture,
    Sound,
}

impl Sort {
    #[cfg(test)]
    pub const ALL: [Self; 6] = [Self::Model, Self::Character, Self::Animation, Self::Material, Self::Picture, Self::Sound];

    pub fn many(self) -> &'static str {
        match self {
            Self::Model => "Models",
            Self::Character => "Characters",
            Self::Animation => "Animations",
            Self::Material => "Materials",
            Self::Picture => "Pictures",
            Self::Sound => "Sounds",
        }
    }
    fn of(class: &str) -> Option<Self> {
        Some(match class {
            "StaticMesh" => Self::Model,
            "SkeletalMesh" => Self::Character,
            "AnimSequence" => Self::Animation,
            "Material" | "MaterialInstanceConstant" => Self::Material,
            "Texture2D" => Self::Picture,
            "SoundWave" => Self::Sound,
            _ => return None,
        })
    }
}

/// One thing in a game.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    /// Its path in the game, and its name too where several lie in one file.
    pub id: String,
    pub name: String,
    pub kind: Sort,
    #[serde(skip)]
    pub place: Place,
    /// What is searched in.
    #[serde(skip)]
    words: String,
}

impl Item {
    fn new(kind: Sort, name: String, place: Place, alone: bool) -> Self {
        let path = place.path.trim_end_matches(".uasset");
        let id = if alone { path.to_string() } else { format!("{path}.{name}") };
        Self { words: id.to_lowercase(), id, name, kind, place }
    }
    /// The folder that it lies in, as people know it from Unreal.
    pub fn folder(&self) -> String {
        self.id.rsplit_once('/').map_or("", |p| p.0).replacen("/Content", "", 1)
    }
    #[cfg(test)]
    pub fn pretend(kind: Sort, name: &str) -> Self {
        Self::new(kind, name.into(), Place { path: format!("Game/Content/Props/{name}.uasset"), at: 0 }, true)
    }
}

/// What was found in a game, and what was in the way.
#[derive(Default)]
pub struct Found {
    pub items: Vec<Item>,
    files: usize,
    /// How many files couldn't be read, by the reason, with one of them.
    unread: BTreeMap<String, (usize, String)>,
    /// The kinds of everything else, to tell why there is nothing to see.
    others: BTreeMap<String, usize>,
}

impl Found {
    fn add(&mut self, f: Self) {
        self.items.extend(f.items);
        for (why, (n, one)) in f.unread {
            self.unread.entry(why).or_insert((0, one)).0 += n;
        }
        for (k, n) in f.others {
            *self.others.entry(k).or_default() += n;
        }
    }
    fn missed(&self) -> usize {
        self.unread.values().map(|u| u.0).sum()
    }
    /// What the person has to know. A few files that can't be read are in every game.
    pub fn notes(&self, troubles: &[String], version: (u32, u32)) -> Vec<String> {
        let mut out: Vec<String> = troubles.iter().take(4).map(|t| format!("A part of the game stayed closed: {t}")).collect();
        if troubles.len() > 4 {
            out.push(format!("{} more parts of the game stayed closed", troubles.len() - 4));
        }
        let missed = self.missed();
        if missed * 20 > self.files {
            let most = self.unread.iter().max_by_key(|u| u.1.0).map_or("", |u| &*u.1.1);
            out.push(format!("{missed} of {} files couldn't be read. One of them says: {most}", self.files));
            if missed * 2 > self.files {
                out.push(format!("Railshot takes this game for one made with Unreal {}.{}. If it is your own game and that is wrong, go back, open More settings and write the right version there", version.0, version.1));
            }
        }
        if self.items.is_empty() && missed * 2 <= self.files {
            let mut kinds: Vec<_> = self.others.iter().collect();
            kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
            let kinds: Vec<String> = kinds.iter().take(4).map(|(k, n)| format!("{n} × {k}")).collect();
            out.push(match &kinds[..] {
                [] => "Only files that come with Unreal itself were found, and none of the game's own".into(),
                k => format!("What is in its {} files is of other kinds: {}", self.files, k.join(", ")),
            });
        }
        out
    }
    /// The same for whoever has to find out what is wrong.
    pub fn report(&self) -> String {
        let mut out = format!("files: {}, unread: {}\n", self.files, self.missed());
        for (k, n) in counts(&self.items) {
            out += &format!("{}: {n}\n", k.many());
        }
        let mut why: Vec<_> = self.unread.values().collect();
        why.sort_by_key(|u| std::cmp::Reverse(u.0));
        for (n, one) in why.into_iter().take(8) {
            out += &format!("unread {n} x {one}\n");
        }
        let mut kinds: Vec<_> = self.others.iter().collect();
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
        out + &format!("other kinds: {}\n", kinds.iter().take(12).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "))
    }
}

/// The same reason for other numbers and files is one reason.
fn reason(path: &str, e: &str) -> String {
    let mut out = String::new();
    for c in e.replace(path, "").chars() {
        let c = if c.is_ascii_digit() { '#' } else { c };
        if c != '#' || !out.ends_with('#') {
            out.push(c);
        }
    }
    out
}

/// Everything in a game that can be brought in by itself, without what comes with Unreal. All cores look for it.
pub fn list(g: &Project, progress: &Progress) -> Result<Found, String> {
    let all: Vec<String> = g.packages().into_iter().filter(|p| !p.starts_with("Engine/") && p.ends_with(".uasset")).collect();
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
    let work = || -> Result<Found, String> {
        let mut out = Found::default();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(path) = all.get(i) else { return Ok(out) };
            if i % 100 == 0 {
                progress.say(format!("File {} of {}", i + 1, all.len()), i as f32 / all.len() as f32)?;
            }
            // What can't be read is left out. Some files are always of a kind that nobody knows.
            let inside = match calm(|| g.contents(path)) {
                Ok(i) => i,
                Err(e) => {
                    out.unread.entry(reason(path, &e)).or_insert_with(|| (0, e.replace(&**path, "a file"))).0 += 1;
                    continue;
                }
            };
            let mut here = vec![];
            for (at, name, class) in inside {
                match Sort::of(&class) {
                    Some(k) => here.push((k, name, at)),
                    None => *out.others.entry(class).or_default() += 1,
                }
            }
            let alone = here.len() == 1;
            out.items.extend(here.into_iter().map(|(kind, name, at)| Item::new(kind, name, Place { path: path.clone(), at }, alone)));
        }
    };
    let found: Vec<Result<Found, String>> = std::thread::scope(|t| {
        let all: Vec<_> = (0..workers).map(|_| t.spawn(work)).collect();
        all.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a file of the game is damaged in a way that Railshot doesn't expect".into()))).collect()
    });
    let mut out = Found { files: all.len(), ..Default::default() };
    for f in found {
        out.add(f?);
    }
    out.items.sort_by_cached_key(|i| (i.kind, i.name.to_lowercase(), i.id.clone()));
    Ok(out)
}

/// Those of this kind whose path has all the words.
pub fn search(items: &[Item], words: &str, kind: Option<Sort>) -> Vec<usize> {
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
    items.iter().enumerate().filter(|(_, i)| kind.is_none_or(|k| k == i.kind) && words.iter().all(|w| i.words.contains(w))).map(|(n, _)| n).collect()
}

/// Things by their ids, or by their plain names where only one has it.
pub fn numbers(items: &[Item], ids: &[String]) -> Result<Vec<usize>, String> {
    let mut out = vec![];
    for id in ids {
        let id = id.trim();
        if let Some(i) = items.iter().position(|i| i.id == id) {
            out.push(i);
            continue;
        }
        let named: Vec<usize> = items.iter().enumerate().filter(|(_, i)| i.name.eq_ignore_ascii_case(id) || i.id.eq_ignore_ascii_case(id)).map(|(n, _)| n).collect();
        match named[..] {
            [i] => out.push(i),
            [] => return Err(format!("there is no '{id}' in this game. Look for it with list_unreal_assets")),
            _ => return Err(format!("several things are called '{id}': {}", named.iter().take(8).map(|i| &*items[*i].id).collect::<Vec<_>>().join(", "))),
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// One thing to look at closely.
pub enum Seen {
    /// With the animation that is meant, if it is about one.
    Model(Box<Model>, Option<String>),
    Picture(RgbaImage),
    Sound(Box<Heard>),
}

#[derive(Clone)]
pub struct Heard {
    pub data: StaticSoundData,
    pub seconds: f32,
    pub loud: Vec<f32>,
}

/// The side of the small pictures.
pub const SMALL: u32 = 176;
const LARGE: u32 = 1024;
/// So many small pictures are kept. They need about 120 KB each.
const KEPT: usize = 1500;

#[derive(Default)]
struct Wants {
    closed: bool,
    /// The last one is wanted most.
    small: Vec<usize>,
    large: Option<usize>,
    /// Nothing where there is no picture to be had.
    done: HashMap<usize, Option<Arc<RgbaImage>>>,
    /// How many small pictures came out, how many didn't, and why the last one didn't.
    painted: usize,
    failed: usize,
    why: String,
    seen: Option<(usize, Result<Seen, String>)>,
    at_work: bool,
}

struct Shared {
    packed: Mutex<Packed>,
    wants: Mutex<Wants>,
    bell: Condvar,
}

impl Shared {
    fn wants(&self) -> MutexGuard<'_, Wants> {
        self.wants.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn packed(&self) -> MutexGuard<'_, Packed> {
        self.packed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// An open game.
pub struct Inside {
    pub game: String,
    pub order: Order,
    pub items: Arc<Vec<Item>>,
    /// What of the game couldn't be read.
    pub notes: Vec<String>,
    shared: Option<Arc<Shared>>,
}

impl Drop for Inside {
    fn drop(&mut self) {
        if let Some(s) = &self.shared {
            s.wants().closed = true;
            s.bell.notify_all();
        }
    }
}

pub fn open(order: &Order, progress: &Progress) -> Result<Inside, String> {
    if super::is_project(order) {
        return Err("only a packaged game can be looked into, because a project needs Unreal to open its files. Bring in the whole project instead, or package it in Unreal and choose the .exe".into());
    }
    let mut packed = packed::look_into(order, progress)?;
    let game = packed.project()?.game.name.clone();
    let (items, notes) = (packed.items.clone(), packed.notes.clone());
    let shared = Arc::new(Shared { packed: Mutex::new(packed), wants: Default::default(), bell: Condvar::new() });
    let own = shared.clone();
    std::thread::Builder::new().name("unreal pictures".into()).spawn(move || painter(&own)).map_err(|e| e.to_string())?;
    progress.say("Done", 1.0)?;
    Ok(Inside { game, order: order.clone(), items, notes, shared: Some(shared) })
}

impl Inside {
    /// A game that isn't there, for the tests of the page.
    #[cfg(test)]
    pub fn pretend() -> Self {
        let mut items = vec![];
        for (k, names) in [
            (Sort::Model, &["SM_Crate", "SM_Barrel", "SM_Fence_Long", "SM_Lamp_Post"][..]),
            (Sort::Character, &["SK_Hero", "SK_Guard"]),
            (Sort::Animation, &["Idle", "Walk_Fwd", "Run_Fwd"]),
            (Sort::Material, &["M_Brick", "MI_Brick_Wet"]),
            (Sort::Picture, &["T_Brick_D", "T_Brick_N"]),
            (Sort::Sound, &["Door_Open", "Footstep_01"]),
        ] {
            items.extend(names.iter().map(|n| Item::pretend(k, n)));
        }
        Self { game: "My Game".into(), order: Order::new("MyGame.exe".into(), Default::default()), items: Arc::new(items), notes: vec![], shared: None }
    }

    /// The small picture of a thing, once it is painted. Asking for it is what gets it painted.
    pub fn small(&self, i: usize) -> Option<Arc<RgbaImage>> {
        let shared = self.shared.as_ref()?;
        let mut w = shared.wants();
        if let Some(p) = w.done.get(&i) {
            return p.clone();
        }
        // What was asked for long ago has been scrolled away since.
        w.small.retain(|x| *x != i);
        w.small.push(i);
        let more = w.small.len().saturating_sub(120);
        w.small.drain(..more);
        shared.bell.notify_all();
        None
    }
    /// The chosen thing is made ready to be looked at, before all small pictures.
    pub fn look_at(&self, i: usize) {
        if let Some(s) = &self.shared {
            let mut w = s.wants();
            (w.large, w.seen) = (Some(i), None);
            s.bell.notify_all();
        }
    }
    pub fn seen(&self) -> Option<(usize, Result<Seen, String>)> {
        self.shared.as_ref()?.wants().seen.take()
    }
    /// How the small pictures went, for the report.
    pub fn went(&self) -> String {
        self.shared.as_ref().map_or(String::new(), |s| {
            let w = s.wants();
            format!("small pictures: {} made, {} not, waiting {}, at work {}. {}\n", w.painted, w.failed, w.small.len(), w.at_work, w.why)
        })
    }
    /// Why there are no small pictures at all, if none of them came out.
    pub fn no_pictures(&self) -> Option<String> {
        let w = self.shared.as_ref()?.wants();
        (w.painted == 0 && w.failed > 5).then(|| w.why.clone())
    }
    /// Whether pictures are still being painted.
    pub fn busy(&self) -> bool {
        self.shared.as_ref().is_some_and(|s| {
            let w = s.wants();
            w.at_work || w.large.is_some() || !w.small.is_empty()
        })
    }
    /// One picture with all of these, for AI tools. The work is for another thread. Also names those without a picture.
    pub fn pictures(&self, which: Vec<usize>) -> Result<impl FnOnce() -> (RgbaImage, Vec<String>) + Send + 'static, String> {
        let shared = self.shared.clone().ok_or("no game is open")?;
        let items = self.items.clone();
        Ok(move || {
            let side = if which.len() == 1 { 640 } else { 192 };
            let (mut own, mut without) = (Painter::default(), vec![]);
            let all: Vec<RgbaImage> = which.into_iter().filter_map(|i| items.get(i)).map(|x| {
                let made = calm(|| own.small(&mut shared.packed(), x, side));
                made.unwrap_or_else(|e| {
                    without.push(format!("{}: {e}", x.id));
                    RgbaImage::new(side, side)
                })
            }).collect();
            (sheet(&all, side), without)
        })
    }
    /// Brings things into the project, while the game stays open.
    pub fn take(&self, chosen: Vec<usize>, root: PathBuf) -> Result<Job, String> {
        let shared = self.shared.clone().ok_or("no game is open")?;
        let order = Order { root, ..self.order.clone() };
        Ok(Job::run(move |p| {
            let _ = p.say("Getting ready", 0.0);
            packed::take(&mut shared.packed(), &chosen, &order, p).map(Outcome::Game)
        }))
    }
}

/// Damaged files must never take the thread down.
fn calm<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("it is damaged in a way that Railshot doesn't expect".into()))
}

fn painter(shared: &Shared) {
    let mut own = Painter::default();
    loop {
        let (large, i) = {
            let mut w = shared.wants();
            loop {
                if w.closed {
                    return;
                }
                if let Some(i) = w.large.take() {
                    w.at_work = true;
                    break (true, i);
                }
                if let Some(i) = w.small.pop() {
                    w.at_work = true;
                    break (false, i);
                }
                w.at_work = false;
                w = shared.bell.wait(w).unwrap_or_else(|e| e.into_inner());
            }
        };
        let mut g = shared.packed();
        let Some(item) = g.items.get(i).cloned() else { continue };
        if large {
            let seen = calm(|| look(&mut g, &item));
            let mut w = shared.wants();
            // Somebody may have chosen another one meanwhile.
            if w.large.is_none() {
                w.seen = Some((i, seen));
            }
        } else {
            let made = calm(|| own.small(&mut g, &item, SMALL));
            let mut w = shared.wants();
            match &made {
                Ok(_) => w.painted += 1,
                // Animations that only change others never have one.
                Err(_) if item.kind == Sort::Animation => {}
                Err(e) => (w.failed, w.why) = (w.failed + 1, e.clone()),
            }
            let picture = made.ok().map(Arc::new);
            if w.done.len() > KEPT {
                w.done.clear();
            }
            w.done.insert(i, picture);
        }
    }
}

/// An animation on the first character that it fits.
fn on_somebody(g: &mut Packed, item: &Item) -> Result<Solid, String> {
    let bones = g.about(&item.place)?;
    let body = g.body_for(&bones).ok_or("no character in this game has its skeleton")?;
    let before = std::mem::replace(&mut g.picked, HashMap::from([(bones, vec![(item.place.clone(), item.name.clone())])]));
    let shape = g.shape(&body, true);
    g.picked = before;
    let why = g.troubles();
    let shape = shape?;
    if shape.raw.clips.is_empty() {
        return Err(why.into_iter().next().unwrap_or_else(|| "nothing moves in it".into()));
    }
    Ok(shape)
}

fn look(g: &mut Packed, item: &Item) -> Result<Seen, String> {
    let shape = match item.kind {
        Sort::Picture => return g.picture(&item.place, 2048).map(Seen::Picture),
        Sort::Sound => return hear(g, &item.place, 220).map(|h| Seen::Sound(Box::new(h))),
        Sort::Material => Solid { pieces: vec![preview::ball()], slots: vec![Some(item.place.clone())], raw: Raw::default() },
        Sort::Animation => on_somebody(g, item)?,
        Sort::Model | Sort::Character => g.shape(&item.place, item.kind == Sort::Character)?,
    };
    let clip = (item.kind == Sort::Animation).then(|| shape.raw.clips.first().map(|c| c.name.clone())).flatten();
    Ok(Seen::Model(Box::new(show(g, shape, LARGE)?), clip))
}

fn hear(g: &mut Packed, at: &Place, parts: usize) -> Result<Heard, String> {
    let (_, bytes) = g.sound(at)?;
    let data = StaticSoundData::from_cursor(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let samples: Vec<f32> = data.frames.iter().map(|f| f.left.abs().max(f.right.abs())).collect();
    Ok(Heard { seconds: samples.len() as f32 / data.sample_rate.max(1) as f32, loud: preview::loudness(&samples, parts), data })
}

/// Paints small pictures, and remembers what several of them need.
#[derive(Default)]
struct Painter {
    paints: HashMap<Place, Paint>,
    /// The last character that an animation was shown on.
    body: Option<(Place, Solid, Vec<Paint>)>,
}

impl Painter {
    fn paints(&mut self, g: &mut Packed, shape: &Solid) -> Vec<Paint> {
        // Only those that something is made of. Some models have dozens of others.
        let used: HashSet<usize> = shape.pieces.iter().map(|p| p.material).collect();
        shape.slots.iter().enumerate().map(|(i, s)| {
            let Some(s) = s.as_ref().filter(|_| used.contains(&i)) else { return Paint::default() };
            if let Some(p) = self.paints.get(s) {
                return p.clone();
            }
            let paint = g.look(s).map(|l| Paint::new(g, &l.1)).unwrap_or_default();
            if self.paints.len() > 400 {
                self.paints.clear();
            }
            self.paints.insert(s.clone(), paint.clone());
            paint
        }).collect()
    }

    fn small(&mut self, g: &mut Packed, item: &Item, side: u32) -> Result<RgbaImage, String> {
        match item.kind {
            Sort::Picture => Ok(preview::square(&g.picture(&item.place, side.max(256))?, side)),
            Sort::Sound => Ok(preview::wave(&hear(g, &item.place, 28)?.loud, side)),
            Sort::Animation => {
                let bones = g.about(&item.place)?;
                let shape = on_somebody(g, item)?;
                let pose: Vec<BonePlace> = {
                    let (c, n) = (&shape.raw.clips[0], shape.raw.bones.len());
                    // A third of the way in, something has usually begun.
                    let k = c.places.len() / n / 3;
                    c.places[k * n..(k + 1) * n].to_vec()
                };
                if self.body.as_ref().is_none_or(|b| b.0 != bones) {
                    let paints = self.paints(g, &shape);
                    self.body = Some((bones, shape, paints));
                }
                let Some((_, shape, paints)) = &self.body else { return Err("nobody fits it".into()) };
                Ok(preview::draw(shape, paints, Some(&pose), side))
            }
            Sort::Material => {
                let shape = Solid { pieces: vec![preview::ball()], slots: vec![Some(item.place.clone())], raw: Raw::default() };
                let paints = self.paints(g, &shape);
                Ok(preview::draw(&shape, &paints, None, side))
            }
            Sort::Model | Sort::Character => {
                let shape = g.shape_alone(&item.place, item.kind == Sort::Character)?;
                let paints = self.paints(g, &shape);
                Ok(preview::draw(&shape, &paints, None, side))
            }
        }
    }
}

/// Several small pictures beside each other, for AI tools.
pub fn sheet(all: &[RgbaImage], side: u32) -> RgbaImage {
    let across = all.len().clamp(1, 6) as u32;
    let mut out = RgbaImage::from_pixel(across * side, all.len().div_ceil(6).max(1) as u32 * side, image::Rgba([70, 70, 74, 255]));
    for (n, p) in all.iter().enumerate() {
        image::imageops::overlay(&mut out, p, (n as u32 % 6 * side) as i64, (n as u32 / 6 * side) as i64);
    }
    out
}

/// How many there are of each kind.
pub fn counts(items: &[Item]) -> BTreeMap<Sort, usize> {
    let mut out = BTreeMap::new();
    for i in items {
        *out.entry(i.kind).or_default() += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real game, for whoever works on this: `UNREAL_GAME=game.exe UNREAL_OUT=folder cargo test -p railshot a_real_game`.
    /// With `UNREAL_PICK` also brings in what has these words.
    #[test]
    fn a_real_game_can_be_looked_into() {
        let (Ok(game), Ok(out)) = (std::env::var("UNREAL_GAME"), std::env::var("UNREAL_OUT")) else { return };
        let (out, now) = (PathBuf::from(out), std::time::Instant::now);
        std::fs::create_dir_all(&out).unwrap();
        let mut order = Order::new(game.into(), out.join("project"));
        order.usmap = std::env::var("UNREAL_USMAP").ok().map(PathBuf::from);
        let t = now();
        let inside = open(&order, &Progress::default()).unwrap();
        eprintln!("notes: {:?}", inside.notes);
        eprintln!("{} things in {:?}: {:?}", inside.items.len(), t.elapsed(), counts(&inside.items));
        for k in Sort::ALL {
            let all = search(&inside.items, &std::env::var("UNREAL_FIND").unwrap_or_default(), Some(k));
            // From all over the list.
            let some: Vec<usize> = all.iter().copied().step_by(all.len().div_ceil(24).max(1)).collect();
            if some.is_empty() {
                continue;
            }
            let (n, t) = (some.len(), now());
            let (sheet, without) = inside.pictures(some).unwrap()();
            eprintln!("{k:?}: {n} pictures in {:?}, without: {without:?}", t.elapsed());
            sheet.save(out.join(format!("{k:?}.png"))).unwrap();
        }
        if let Ok(words) = std::env::var("UNREAL_PICK") {
            let t = now();
            let chosen = words.split('|').flat_map(|w| search(&inside.items, w, None)).collect();
            let made = packed::take(&mut inside.shared.as_ref().unwrap().packed(), &chosen_once(chosen), &order, &Progress::default()).unwrap();
            eprintln!("{made:#?} in {:?}", t.elapsed());
        }
    }
    fn chosen_once(mut all: Vec<usize>) -> Vec<usize> {
        all.sort();
        all.dedup();
        all
    }

    #[test]
    fn a_game_says_what_is_in_the_way() {
        let mut f = Found { files: 100, ..Default::default() };
        f.unread.insert("x".into(), (3, "a.uasset is damaged".into()));
        f.others.insert("Blueprint".into(), 7);
        assert!(f.notes(&[], (5, 4))[0].contains("7 × Blueprint"));
        f.items.push(Item::pretend(Sort::Model, "SM_Wall"));
        assert!(f.notes(&[], (5, 4)).is_empty());
        f.unread.insert("y".into(), (60, "there is no name 7".into()));
        let n = f.notes(&["the key doesn't fit game.pak".into()], (5, 4)).join("\n");
        assert!(n.contains("game.pak") && n.contains("63 of 100") && n.contains("no name 7") && n.contains("Unreal 5.4"), "{n}");
        assert_eq!(reason("A/b.uasset", "A/b.uasset: there is no name 512"), reason("A/c.uasset", "A/c.uasset: there is no name 9"));
    }

    #[test]
    fn things_are_found_by_their_names_and_folders() {
        let mut items: Vec<Item> = ["SM_Wall", "SM_Door", "T_Wall"].iter().map(|n| Item::pretend(if n.starts_with('T') { Sort::Picture } else { Sort::Model }, n)).collect();
        items.push(Item::new(Sort::Model, "SM_Wall".into(), Place { path: "Game/Content/Old/Pack.uasset".into(), at: 3 }, false));
        assert_eq!(search(&items, "wall", None), [0, 2, 3]);
        assert_eq!(search(&items, "WALL props", Some(Sort::Model)), [0]);
        assert_eq!(items[0].folder(), "Game/Props");
        assert_eq!(items[3].id, "Game/Content/Old/Pack.SM_Wall");
        let ids = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(numbers(&items, &ids(&["sm_door", "Game/Content/Old/Pack.SM_Wall", "SM_Door"])).unwrap(), [1, 3]);
        assert!(numbers(&items, &ids(&["SM_Wall"])).unwrap_err().contains("several"));
        assert!(numbers(&items, &ids(&["SM_Roof"])).is_err());
    }
}

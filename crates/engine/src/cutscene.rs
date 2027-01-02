//! Cutscenes: short films inside a scene. A camera that goes from view to view, objects and characters that move and
//! act, words, sounds, and messages to scripts, all at their times. They are kept in the scene file.

use crate::render::View;
use crate::scene::Scene;
use crate::world::{How, PLAYER, STEP, Sound, World};
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// For AI tools.
pub const GUIDE: &str = r##"A cutscene is a short film inside a scene. It is made with change_scene and kept in the scene file:
{"op": "cutscene", "name": "intro", "cutscene": {
  "seconds": 9, "start": true, "fade_in": 1, "fade_out": 0.6,
  "camera": [
    {"at": 0, "eye": [0, 6, 18], "target": [0, 1, 0], "fov": 50},
    {"at": 4, "eye": [3, 1.6, 4], "look": "Guard", "fov": 32},
    {"at": 4.5, "eye": [-2, 1.5, 3], "look": "Guard", "fov": 28, "way": "cut", "shake": 0.3},
    {"at": 9, "eye": [-1.4, 1.5, 2.4], "look": "Guard", "fov": 24}],
  "actors": [{"object": "Guard",
    "path": [{"at": 1, "position": [6, 0, 0], "stand_on": 0}, {"at": 4, "position": [0, 0, 0], "stand_on": 0, "rotation": [0, 20, 0]}],
    "animations": [{"at": 5, "name": "Wave"}, {"at": 7, "name": "Crossed", "seconds": 2}],
    "faces": [{"at": 5, "name": "smile"}]}],
  "words": [{"at": 5, "seconds": 3, "who": "Guard", "text": "You made it. Come in."}],
  "sounds": [{"at": 4.5, "name": "land/stone", "volume": 0.5}],
  "events": [{"at": 8.5, "send": "gate_open", "value": 1}]}}
All times are seconds from its start. Only what is given changes, a list takes the place of the old list, and actors are found by
their object, so one actor can be changed alone ({"object": "Guard", "delete": true} takes one out). {"op": "cutscene", "name":
"intro", "delete": true} removes it. Objects are given by name or id. The answer's notes tell what doesn't fit the scene.

SETTINGS  seconds. start: plays by itself when the scene starts. bars: the dark bars of the cinema (true). fade_in, fade_out: seconds
  from and to black. skip: Space ends it early (true). show_player: the player's own figure can be seen (true). put_back: everybody
  goes back to where they were at the end (false). music: a piece or sound that plays meanwhile.
CAMERA  Keys with a place. eye, and target (a point) or look (an object to follow with the eye). fov in degrees: 50 is wide, 35 usual,
  20 a close-up from afar. roll tilts. shake from 0 to 1 is a camera held in the hand. way is how it gets to this key: smooth
  (slow at both ends), straight (always equally fast) or cut (at once: a new shot). Without a camera the player's view stays.
  To hold a shot still, let the next key be a cut, or give two keys the same place.
ACTORS  path: where the object is at which time, position being its centre, or with stand_on the height of the ground below it.
  Before the first key they start from where they stand. Characters walk or run by themselves as fast as the path needs, look where they
  go, and stand on the ground below. About 1.5 m a second is a walk, 4 a run. rotation turns them when they have arrived.
  Everything else, such as doors, gates and lamps, moves and turns exactly as the keys say.
  animations: played once, or again and again for `seconds`, or with "hold": true until the next. faces: a name, or "" for the usual one.
  only_here: true for somebody or something that is only there in the cutscene.
  The player's own body (the scene's player `body`) can be an actor, and the game goes on from where it ends up.
WORDS  who and text at the bottom of the picture. Give every word time to be read: 2 s and 0.06 s for each letter.
EVENTS  Messages to scripts, received with on("gate_open", function(value) ... end). They are also sent when it is skipped.
IN SCRIPTS  cutscene("intro") plays it and returns its seconds, cutscene() ends it, and on("cutscene_end", function(name) ... end) tells
  when it is over. For a body that falls, send an event and call o:fall() in the script.

MAKING A GOOD ONE  Begin wide to show the place, then go closer to who matters. Hold each shot for 2 to 5 seconds. Move the camera
  slowly, or not at all while somebody speaks. Cut to another angle rather than flying a long way, and stay on the same side of two
  people who talk. Put the camera at the height of the eyes, about 1.5 m, lower to make somebody look mighty.
CHECKING  look_at_cutscene gives pictures of several moments in one. Look at them after every change: is everybody in the picture, does a
  wall or a tree stand in front of the camera? Then play and read_log to see the events.
"##;

/// How something arrives at a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// In a soft curve, slow at the start and at the end.
    #[default]
    Smooth,
    /// Straight and always equally fast.
    Straight,
    /// Not at all: it is there at once, as with a cut in a film.
    Cut,
}
impl Way {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Smooth, "Smooth"),
        (Self::Straight, "Straight"),
        (Self::Cut, "Cut"),
    ];
}

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
fn yes() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cutscene {
    pub name: String,
    /// How long it is.
    pub seconds: f32,
    /// It plays by itself when the scene starts.
    #[serde(skip_serializing_if = "usual")]
    pub start: bool,
    /// Dark bars above and below, as in the cinema.
    pub bars: bool,
    /// Seconds from black at the start, and to black at the end.
    pub fade_in: f32,
    pub fade_out: f32,
    /// Space or Enter ends it early.
    pub skip: bool,
    /// Whether the player's own figure can be seen meanwhile.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub show_player: bool,
    /// Everything goes back to where it was when it is over.
    #[serde(skip_serializing_if = "usual")]
    pub put_back: bool,
    /// Music while it plays. The scene's own goes on after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub camera: Vec<Shot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actors: Vec<Actor>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Words>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Noise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
}

impl Default for Cutscene {
    fn default() -> Self {
        Self {
            name: "intro".into(),
            seconds: 6.0,
            start: false,
            bars: true,
            fade_in: 0.0,
            fade_out: 0.0,
            skip: true,
            show_player: true,
            put_back: false,
            music: None,
            camera: vec![],
            actors: vec![],
            words: vec![],
            sounds: vec![],
            events: vec![],
        }
    }
}

/// Where the camera is at one time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    pub at: f32,
    pub eye: [f32; 3],
    /// The point it looks at.
    pub target: [f32; 3],
    /// The object it looks at instead, wherever that goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<u32>,
    /// From top to bottom, in degrees. Small is like a long lens.
    pub fov: f32,
    #[serde(skip_serializing_if = "usual")]
    pub roll: f32,
    /// As of a camera held in the hand. 0 is none, 1 is a lot.
    #[serde(skip_serializing_if = "usual")]
    pub shake: f32,
    #[serde(skip_serializing_if = "usual")]
    pub way: Way,
}
impl Default for Shot {
    fn default() -> Self {
        Self {
            at: 0.0,
            eye: [0.0, 1.6, 5.0],
            target: [0.0, 1.2, 0.0],
            look: None,
            fov: 45.0,
            roll: 0.0,
            shake: 0.0,
            way: Way::Smooth,
        }
    }
}

/// What one object does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actor {
    pub object: u32,
    /// Only seen while the cutscene plays.
    #[serde(skip_serializing_if = "usual")]
    pub only_here: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Stand>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<Act>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<Mood>,
}

/// Where an object is at one time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stand {
    pub at: f32,
    /// The centre, as in the scene.
    pub position: [f32; 3],
    /// Left out, characters look where they go and other things keep their direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "usual")]
    pub way: Way,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Act {
    pub at: f32,
    pub name: String,
    /// Again and again for so long. 0 plays it once.
    #[serde(skip_serializing_if = "usual")]
    pub seconds: f32,
    /// Stay in its last pose until the next one.
    #[serde(skip_serializing_if = "usual")]
    pub hold: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mood {
    pub at: f32,
    /// Empty for the usual face that blinks by itself.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Words {
    pub at: f32,
    pub seconds: f32,
    /// Who says it. Shown before the words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    pub text: String,
}
impl Default for Words {
    fn default() -> Self {
        Self {
            at: 0.0,
            seconds: 2.5,
            who: String::new(),
            text: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Noise {
    pub at: f32,
    pub name: String,
    pub volume: f32,
}
impl Default for Noise {
    fn default() -> Self {
        Self {
            at: 0.0,
            name: "confirm".into(),
            volume: 0.8,
        }
    }
}

/// A message to the scripts, as `send` makes one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Event {
    pub at: f32,
    pub send: String,
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub value: serde_json::Value,
}

/// Everything that has a time in a cutscene.
pub trait Timed {
    fn at(&self) -> f32;
}
macro_rules! timed {
    ($($t:ty),*) => { $(impl Timed for $t {
        fn at(&self) -> f32 { self.at }
    })* };
}
timed!(Shot, Stand, Act, Mood, Words, Noise, Event);

fn sort<T: Timed>(list: &mut [T]) {
    list.sort_by(|a, b| a.at().total_cmp(&b.at()));
}

const MOST: usize = 2000;

impl Cutscene {
    /// Put everything in the order of its time.
    pub fn sort(&mut self) {
        sort(&mut self.camera);
        sort(&mut self.words);
        sort(&mut self.sounds);
        sort(&mut self.events);
        for a in &mut self.actors {
            sort(&mut a.path);
            sort(&mut a.animations);
            sort(&mut a.faces);
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let n = &self.name;
        let wrong = |what: &str| Err(format!("the cutscene '{n}': {what}"));
        if n.trim().is_empty() || n.len() > 64 {
            return Err("a cutscene needs a name of up to 64 letters".into());
        }
        if !(0.1..=3600.0).contains(&self.seconds) {
            return wrong("seconds must be from 0.1 to 3600");
        }
        if !(0.0..=60.0).contains(&self.fade_in) || !(0.0..=60.0).contains(&self.fade_out) {
            return wrong("fade_in and fade_out must be from 0 to 60 seconds");
        }
        let own = |a: &Actor| {
            a.path
                .iter()
                .map(Timed::at)
                .chain(a.animations.iter().map(Timed::at))
                .chain(a.faces.iter().map(Timed::at))
                .collect::<Vec<_>>()
        };
        let times = self
            .camera
            .iter()
            .map(Timed::at)
            .chain(self.words.iter().map(Timed::at))
            .chain(self.sounds.iter().map(Timed::at));
        let times: Vec<f32> = times
            .chain(self.events.iter().map(Timed::at))
            .chain(self.actors.iter().flat_map(own))
            .collect();
        if times.len() > MOST {
            return wrong(&format!("the most are {MOST} keys"));
        }
        if let Some(t) = times.iter().find(|t| !(0.0..=3600.0).contains(*t)) {
            return wrong(&format!("the time {t} is out of range"));
        }
        let near = |v: &[f32; 3]| v.iter().all(|v| v.is_finite() && v.abs() <= 10_000.0);
        for s in &self.camera {
            if !near(&s.eye)
                || !near(&s.target)
                || !(5.0..=130.0).contains(&s.fov)
                || !(-360.0..=360.0).contains(&s.roll)
                || !(0.0..=3.0).contains(&s.shake)
            {
                return wrong(
                    "a camera key needs places in range, a fov of 5 to 130, a roll of -360 to 360 and a shake of 0 to 3",
                );
            }
        }
        for (i, a) in self.actors.iter().enumerate() {
            if self.actors[..i].iter().any(|b| b.object == a.object) {
                return wrong(&format!("the object {} is there twice", a.object));
            }
            if a.path
                .iter()
                .any(|k| !near(&k.position) || k.rotation.is_some_and(|r| !near(&r)))
            {
                return wrong("a place of an actor is out of range");
            }
        }
        let long = |v: f32| (0.0..=3600.0).contains(&v);
        if self
            .words
            .iter()
            .any(|w| !long(w.seconds) || w.text.len() > 2000)
            || self
                .actors
                .iter()
                .flat_map(|a| &a.animations)
                .any(|a| !long(a.seconds))
        {
            return wrong("a length is out of range, or a text is too long");
        }
        if self.sounds.iter().any(|s| !(0.0..=4.0).contains(&s.volume)) {
            return wrong("the volume of a sound must be from 0 to 4");
        }
        Ok(())
    }

    /// Whether a camera is part of it, so that it takes over the view.
    /// What doesn't fit the scene, in plain words. Nothing of it stops the cutscene.
    pub fn troubles(&self, scene: &Scene, library: &crate::assets::Library) -> Vec<String> {
        let mut all = vec![];
        for a in &self.actors {
            let Some(o) = scene.get(a.object) else {
                all.push(format!(
                    "there is no object with the id {} any more",
                    a.object
                ));
                continue;
            };
            let rig = library.rig(o);
            for x in a
                .animations
                .iter()
                .filter(|x| !x.name.is_empty() && x.name != "none")
            {
                match rig {
                    None => all.push(format!("'{}' has no animations", o.name)),
                    Some(r) if r.find(&x.name).is_none() => {
                        all.push(format!("'{}': {}", o.name, crate::rig::no_such(r, &x.name)))
                    }
                    _ => {}
                }
            }
            let faces = o
                .model
                .as_deref()
                .and_then(|m| library.find(m))
                .map_or(vec![], |m| library.models[m].1.faces());
            for f in a.faces.iter().filter(|f| {
                !f.name.is_empty() && !faces.iter().any(|n| n.eq_ignore_ascii_case(&f.name))
            }) {
                all.push(format!(
                    "'{}' has no face '{}'{}",
                    o.name,
                    f.name,
                    if faces.is_empty() {
                        String::new()
                    } else {
                        format!(". There are: {}", faces.join(", "))
                    }
                ));
            }
        }
        if self
            .camera
            .iter()
            .any(|s| s.look.is_some_and(|id| scene.get(id).is_none()))
        {
            all.push("the camera looks at an object that isn't there any more".into());
        }
        let mut times = self
            .camera
            .iter()
            .map(Timed::at)
            .chain(self.words.iter().map(Timed::at))
            .chain(self.events.iter().map(Timed::at))
            .chain(self.actors.iter().flat_map(|a| {
                a.path
                    .iter()
                    .map(Timed::at)
                    .chain(a.animations.iter().map(Timed::at))
            }));
        if times.any(|t| t > self.seconds) {
            all.push(format!(
                "something comes after its end at {} s, and is never seen",
                self.seconds
            ));
        }
        all.dedup();
        all
    }

    pub fn films(&self) -> bool {
        !self.camera.is_empty()
    }

    /// The view at a time. `place` tells where an object is, and how tall.
    pub fn view(&self, t: f32, place: impl Fn(u32) -> Option<(Vec3, f32)>) -> Option<View> {
        let (times, ways): (Vec<f32>, Vec<Way>) = self.camera.iter().map(|s| (s.at, s.way)).unzip();
        let of = |f: &dyn Fn(&Shot) -> Vec3| {
            path(
                &times,
                &ways,
                &self.camera.iter().map(f).collect::<Vec<_>>(),
                t,
            )
        };
        let eye = of(&|s| s.eye.into())?;
        // Of somebody, the face is the middle of the picture and not the belt.
        let target = of(&|s| {
            s.look
                .and_then(&place)
                .map_or(s.target.into(), |(at, tall)| at + Vec3::Y * tall * 0.25)
        })?;
        let lens = of(&|s| Vec3::new(s.fov, s.roll, s.shake))?;
        Some(View {
            eye,
            rot: looking(eye, target, lens.y) * hand(t, lens.z),
            fov: lens.x.to_radians(),
        })
    }

    pub fn overlay(&self, t: f32) -> Overlay {
        let left = self.seconds - t;
        let soft = |v: f32| {
            let v = v.clamp(0.0, 1.0);
            v * v * (3.0 - 2.0 * v)
        };
        // Nothing to slide in behind a black picture.
        let bar = |fade: f32, away: f32| if fade > 0.0 { 1.0 } else { soft(away / 0.5) };
        let dark = |fade: f32, away: f32| {
            if fade > 0.0 {
                1.0 - soft(away / fade)
            } else {
                0.0
            }
        };
        let words = self
            .words
            .iter()
            .rev()
            .find(|w| (w.at..w.at + w.seconds).contains(&t) && !w.text.is_empty());
        Overlay {
            bars: if self.bars {
                bar(self.fade_in, t).min(bar(self.fade_out, left))
            } else {
                0.0
            },
            black: dark(self.fade_in, t).max(dark(self.fade_out, left)),
            words: words.map(|w| (w.who.clone(), w.text.clone())),
            skip: self.skip && (0.8..4.0).contains(&t),
        }
    }
}

/// From a place towards a point, tilted by some degrees.
pub fn looking(eye: Vec3, target: Vec3, roll: f32) -> Quat {
    let d = (target - eye).normalize_or(Vec3::NEG_Z);
    let yaw = if d.x.abs() + d.z.abs() < 1e-4 {
        0.0
    } else {
        (-d.x).atan2(-d.z)
    };
    Quat::from_rotation_y(yaw)
        * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin())
        * Quat::from_rotation_z(roll.to_radians())
}

/// The slow, uneven movement of a hand that holds a camera.
fn hand(t: f32, k: f32) -> Quat {
    if k <= 0.0 {
        return Quat::IDENTITY;
    }
    let wave = |a: f32, b: f32, c: f32| {
        ((t * a + c).sin() + 0.6 * (t * b + a).sin() + 0.25 * (t * (a + b) * 1.7 + c).sin())
            * k
            * 0.012
    };
    Quat::from_euler(
        EulerRot::YXZ,
        wave(1.7, 3.1, 0.4),
        wave(2.3, 4.3, 1.9),
        wave(1.3, 2.9, 3.0) * 0.6,
    )
}

/// A value on its way through some others at their times.
pub fn path(times: &[f32], ways: &[Way], values: &[Vec3], t: f32) -> Option<Vec3> {
    let Some(i) = times.iter().rposition(|k| *k <= t) else {
        return values.first().copied();
    };
    let Some(next) = times.get(i + 1).copied() else {
        return values.get(i).copied();
    };
    let (from, to, way, long) = (values[i], values[i + 1], ways[i + 1], next - times[i]);
    let u = ((t - times[i]) / long.max(1e-5)).clamp(0.0, 1.0);
    match way {
        Way::Cut => return Some(from),
        Way::Straight => return Some(from.lerp(to, u)),
        Way::Smooth => {}
    }
    // How fast it passes a key: as fast as the ways before and after it let it, without ever going too far.
    let speed = |k: usize| -> Vec3 {
        let slope = |b: usize| {
            (b > 0 && b < times.len() && ways[b] != Way::Cut)
                .then(|| (values[b] - values[b - 1]) / (times[b] - times[b - 1]).max(1e-5))
        };
        match (slope(k), slope(k + 1)) {
            (Some(a), Some(_)) if ways[k] == Way::Straight => a,
            (Some(_), Some(b)) if ways[k + 1] == Way::Straight => b,
            (Some(a), Some(b)) => {
                let mix = |a: f32, b: f32| {
                    if a * b <= 0.0 {
                        0.0
                    } else {
                        2.0 * a * b / (a + b)
                    }
                };
                Vec3::new(mix(a.x, b.x), mix(a.y, b.y), mix(a.z, b.z))
            }
            _ => Vec3::ZERO,
        }
    };
    let (a, b) = (speed(i) * long, speed(i + 1) * long);
    let (u2, u3) = (u * u, u * u * u);
    Some(
        from * (2.0 * u3 - 3.0 * u2 + 1.0)
            + a * (u3 - 2.0 * u2 + u)
            + to * (3.0 * u2 - 2.0 * u3)
            + b * (u3 - u2),
    )
}

/// What is painted over the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// From 0 to 1.
    pub bars: f32,
    pub black: f32,
    /// Who says something, and what.
    pub words: Option<(String, String)>,
    /// Tell how to skip.
    pub skip: bool,
}

impl Overlay {
    /// `corner` is how round the picture is.
    pub fn paint(&self, paint: &egui::Painter, area: egui::Rect, corner: u8) {
        use egui::{Align2, Color32, CornerRadius, FontId, Rect, pos2, vec2};
        let black = |a: f32| Color32::from_black_alpha((a * 255.0) as u8);
        let high = area.height() * BAR;
        if self.bars > 0.0 {
            let b = high * self.bars;
            paint.rect_filled(
                Rect::from_min_size(area.min, vec2(area.width(), b)),
                CornerRadius {
                    nw: corner,
                    ne: corner,
                    ..Default::default()
                },
                Color32::BLACK,
            );
            paint.rect_filled(
                Rect::from_min_max(pos2(area.min.x, area.max.y - b), area.max),
                CornerRadius {
                    sw: corner,
                    se: corner,
                    ..Default::default()
                },
                Color32::BLACK,
            );
        }
        if self.black > 0.0 {
            paint.rect_filled(area, CornerRadius::same(corner), black(self.black));
        }
        let size = (area.height() * 0.032).clamp(9.0, 64.0);
        let font = FontId::proportional(size);
        if let Some((who, text)) = &self.words {
            let mut job = egui::text::LayoutJob::default();
            let style = |color| egui::TextFormat {
                font_id: font.clone(),
                color,
                ..Default::default()
            };
            if !who.is_empty() {
                job.append(who, 0.0, style(Color32::from_rgb(255, 190, 120)));
                job.append("   ", 0.0, style(Color32::WHITE));
            }
            job.append(text, 0.0, style(Color32::from_rgb(244, 242, 238)));
            job.wrap.max_width = area.width() * 0.72;
            job.halign = egui::Align::Center;
            let lines = paint.layout_job(job);
            let at = pos2(
                area.center().x,
                area.max.y - area.height() * (BAR + 0.03) - lines.size().y,
            );
            for by in [vec2(1.0, 1.0), vec2(0.0, 2.0)] {
                paint.galley_with_override_text_color(
                    at + by * size / 24.0,
                    lines.clone(),
                    black(0.75),
                );
            }
            paint.galley(at, lines, Color32::WHITE);
        }
        if self.skip {
            paint.text(
                pos2(area.max.x - size, area.max.y - high * 0.5),
                Align2::RIGHT_CENTER,
                "Space to skip",
                FontId::proportional(size * 0.6),
                Color32::from_white_alpha(140),
            );
        }
    }
    /// The same on a finished picture, without the words.
    pub fn stain(&self, image: &mut crate::render::Image) {
        let (high, k) = (
            (image.height as f32 * BAR * self.bars) as u32,
            1.0 - self.black,
        );
        for (i, p) in image.rgba.chunks_exact_mut(4).enumerate() {
            let y = i as u32 / image.width;
            let k = if y < high || y >= image.height - high {
                0.0
            } else {
                k
            };
            p[..3].iter_mut().for_each(|c| *c = (*c as f32 * k) as u8);
        }
    }
}

/// How high the dark bars are, of the whole height.
const BAR: f32 = 0.11;

/// Between the game and its scripts: what they ask for, and what they are told.
#[derive(Default)]
pub struct Post {
    /// Play this one, or end the one that plays.
    pub ask: Option<Option<String>>,
    pub told: Vec<(String, serde_json::Value)>,
}

/// An actor at work.
struct Member {
    id: u32,
    times: Vec<f32>,
    ways: Vec<Way>,
    places: Vec<Vec3>,
    turns: Vec<Quat>,
    /// Which keys say where to look.
    turned: Vec<bool>,
    /// Somebody who looks where they go, and stands on the ground.
    walks: bool,
    tall: f32,
    yaw: f32,
    /// How far the ground has lifted them.
    lift: f32,
    only_here: bool,
    first: (Vec3, Quat),
    animation: Option<String>,
    face: Option<u8>,
    /// When the animation ends that goes on again and again.
    until: f32,
}

/// A cutscene that plays in a world.
pub struct Run {
    pub cut: Rc<Cutscene>,
    pub time: f32,
    cast: Vec<Member>,
    /// Nobody hears or learns anything of it, as in the editor.
    quiet: bool,
}

fn yaw_of(q: Quat) -> f32 {
    let v = q * Vec3::Z;
    v.x.atan2(v.z)
}

/// Before the game starts: those who are only there in a cutscene aren't there yet.
pub fn prepare(world: &mut World) {
    let ids: Vec<u32> = world
        .scene
        .cutscenes
        .iter()
        .flat_map(|c| &c.actors)
        .filter(|a| a.only_here)
        .map(|a| a.object)
        .collect();
    for id in ids {
        if let Some(o) = world.scene.get_mut(id) {
            (o.visible, o.solid) = (false, false);
            world.remake(id);
        }
    }
}

/// The one that plays by itself when a scene starts.
pub fn first(scene: &Scene) -> Option<&Cutscene> {
    scene.cutscenes.iter().find(|c| c.start)
}

impl Run {
    pub fn new(world: &mut World, cut: &Cutscene, quiet: bool) -> Self {
        let mut cut = cut.clone();
        cut.sort();
        let mut cast = vec![];
        for a in &cut.actors {
            let Some(i) = world.at(a.object) else {
                continue;
            };
            let (first, o) = (world.things[i].new, &world.scene.objects[i]);
            let (walks, tall) = (world.things[i].mover.is_some(), o.scale().y);
            let (animation, turn) = (o.animation.clone(), first.1);
            // They set off from where they are, unless there is a key for the start.
            let start = (!a.path.is_empty() && a.path[0].at > 0.01).then_some((
                0.0,
                Way::Smooth,
                first.0,
                Some(turn),
            ));
            let keys = a.path.iter().map(|k| {
                let turn = k
                    .rotation
                    .map(|r| r.map(f32::to_radians))
                    .map(|[x, y, z]| Quat::from_euler(EulerRot::YXZ, y, x, z));
                (k.at, k.way, Vec3::from(k.position), turn)
            });
            let mut m = Member {
                id: a.object,
                times: vec![],
                ways: vec![],
                places: vec![],
                turns: vec![],
                turned: vec![],
                walks,
                tall,
                yaw: yaw_of(turn),
                lift: 0.0,
                only_here: a.only_here,
                first,
                animation,
                face: world.things[i].mover.as_ref().and_then(|m| m.motion.face),
                until: f32::MAX,
            };
            let mut last = turn;
            for (at, way, place, turn) in start.into_iter().chain(keys) {
                last = turn.unwrap_or(last);
                m.times.push(at);
                m.ways.push(way);
                m.places.push(place);
                m.turns.push(last);
                m.turned.push(turn.is_some());
            }
            cast.push(m);
        }
        let mut run = Self {
            cut: Rc::new(cut),
            time: 0.0,
            cast,
            quiet,
        };
        run.enter(world);
        run
    }

    fn enter(&mut self, world: &mut World) {
        for m in self.cast.iter().filter(|m| m.only_here) {
            if let Some(o) = world.scene.get_mut(m.id) {
                o.visible = true;
                world.changed = true;
            }
        }
        for m in &mut self.cast {
            m.put(world, 0.0, true);
        }
        if !self.quiet {
            world
                .post
                .told
                .push(("cutscene_start".into(), self.cut.name.clone().into()));
            if let Some(name) = self.cut.music.clone() {
                world.play(Sound {
                    name,
                    volume: world.scene.sound.music_volume,
                    pitch: 1.0,
                    at: None,
                    how: How::Music(0.8),
                });
            }
        }
    }

    /// Whether this object belongs to it and is moved by it.
    pub fn moves(&self, id: u32) -> bool {
        self.cast.iter().any(|m| m.id == id && !m.times.is_empty())
    }

    /// One step. Returns whether it goes on.
    pub fn step(&mut self, world: &mut World) -> bool {
        let (from, to) = (self.time, self.time + STEP);
        // What is at the very start belongs to the first step, and nothing is ever done twice.
        let now = |at: f32| (from..to).contains(&at) || from == 0.0 && at <= 0.0;
        for (m, a) in self
            .cast
            .iter_mut()
            .map(|m| (m.id, m))
            .filter_map(|(id, m)| Some((m, self.cut.actors.iter().find(|a| a.object == id)?)))
        {
            m.put(world, to, false);
            let ended = (from..to).contains(&m.until);
            if let Some(act) = a.animations.iter().rev().find(|x| now(x.at)) {
                m.until = if act.seconds > 0.0 {
                    act.at + act.seconds
                } else {
                    f32::MAX
                };
                m.act(world, act);
            } else if ended {
                m.until = f32::MAX;
                if let Some(o) = world.scene.get_mut(m.id) {
                    o.animation = m.animation.clone();
                }
            }
            if let Some(mood) = a.faces.iter().rev().find(|x| now(x.at)) {
                m.look(world, Some(&mood.name));
            }
        }
        if !self.quiet {
            for s in self.cut.sounds.iter().filter(|s| now(s.at)) {
                world.play(Sound {
                    name: s.name.clone(),
                    volume: s.volume,
                    pitch: 1.0,
                    at: None,
                    how: How::Once,
                });
            }
            let told = self
                .cut
                .events
                .iter()
                .filter(|e| now(e.at) && !e.send.is_empty())
                .map(|e| (e.send.clone(), e.value.clone()));
            world.post.told.extend(told);
        }
        self.time = to;
        to < self.cut.seconds
    }

    /// End it now. What it would still have told the scripts is told at once, and everybody is where they would have ended up.
    pub fn finish(mut self, world: &mut World) {
        let rest = self
            .cut
            .events
            .iter()
            .filter(|e| e.at >= self.time && !e.send.is_empty())
            .map(|e| (e.send.clone(), e.value.clone()));
        let early = self.time < self.cut.seconds - STEP;
        if !self.quiet {
            world.post.told.extend(rest);
            world
                .post
                .told
                .push(("cutscene_end".into(), self.cut.name.clone().into()));
            if self.cut.music.is_some() {
                let (name, volume) = (
                    world.scene.sound.music.clone(),
                    world.scene.sound.music_volume,
                );
                let name = if name == "none" { String::new() } else { name };
                world.play(Sound {
                    name,
                    volume,
                    pitch: 1.0,
                    at: None,
                    how: How::Music(1.5),
                });
            }
        }
        for m in &mut self.cast {
            if self.cut.put_back {
                if !m.times.is_empty() {
                    world.set_pose(m.id, m.first.0, m.first.1, true);
                }
            } else if early {
                m.put(world, self.cut.seconds, true);
            }
            m.rest(world);
            if m.only_here
                && let Some(o) = world.scene.get_mut(m.id)
            {
                o.visible = false;
                world.changed = true;
            }
        }
    }

    /// As if it had never begun.
    pub fn forget(mut self, world: &mut World) {
        for m in &mut self.cast {
            if !m.times.is_empty() {
                world.set_pose(m.id, m.first.0, m.first.1, true);
            }
            m.rest(world);
            if m.only_here
                && let Some(o) = world.scene.get_mut(m.id)
            {
                o.visible = false;
                world.changed = true;
            }
        }
    }

    /// Go on from another time, without telling anybody what was before.
    pub fn jump(&mut self, world: &mut World, to: f32) {
        let quiet = std::mem::replace(&mut self.quiet, true);
        self.seek(world, to);
        self.quiet = quiet;
    }

    /// Show another time, in a world that only shows and doesn't play. Animations need the moments before it.
    pub fn seek(&mut self, world: &mut World, to: f32) {
        let to = to.clamp(0.0, self.cut.seconds);
        // A little further is quickest by going there.
        if to < self.time || to > self.time + 0.5 {
            let busy = |a: &Actor| {
                a.animations
                    .iter()
                    .filter(|x| x.at <= to)
                    .map(|x| x.at)
                    .next_back()
            };
            let began = self.cut.actors.iter().filter_map(busy).fold(to, f32::min);
            let from = began.clamp((to - 6.0).max(0.0), (to - 0.9).max(0.0));
            for m in &mut self.cast {
                m.rest(world);
                (m.until, m.lift, m.yaw) = (f32::MAX, 0.0, yaw_of(m.first.1));
                m.put(world, from, true);
                let Some(a) = self.cut.actors.iter().find(|a| a.object == m.id) else {
                    continue;
                };
                if let Some(x) = a
                    .animations
                    .iter()
                    .rev()
                    .find(|x| x.at < from && (x.hold || x.at + x.seconds > from))
                {
                    m.until = if x.seconds > 0.0 {
                        x.at + x.seconds
                    } else {
                        f32::MAX
                    };
                    m.act(world, x);
                }
                if let Some(x) = a.faces.iter().rev().find(|x| x.at < from) {
                    m.look(world, Some(&x.name));
                }
            }
            self.time = from;
        }
        while self.time < to - STEP * 0.5 {
            self.ahead(world);
        }
    }

    /// One step in a world that only shows.
    pub fn ahead(&mut self, world: &mut World) -> bool {
        world.begin_step();
        let on = self.step(world);
        let eye = self.view(world, 1.0).map_or(Vec3::ZERO, |v| v.eye);
        world.animate((Vec3::ZERO, true), (Vec3::ZERO, Quat::IDENTITY), eye);
        on
    }

    /// The view between the last step (0) and this one (1). Nothing when it has no camera.
    pub fn view(&self, world: &World, t: f32) -> Option<View> {
        let place = |id: u32| {
            let i = world.at(id)?;
            let (a, b) = (world.things[i].old.0, world.things[i].new.0);
            Some((a.lerp(b, t), world.scene.objects[i].scale().y))
        };
        // At a cut there is nothing in between.
        let now = (self.time - STEP * (1.0 - t)).max(0.0);
        let cut = self
            .cut
            .camera
            .iter()
            .any(|s| s.way == Way::Cut && s.at > now && s.at <= self.time + 1e-3);
        // Time goes in steps, so a key may be reached a hair before its own time.
        self.cut
            .view(if cut { self.time } else { now } + 1e-3, place)
    }
    pub fn overlay(&self) -> Overlay {
        self.cut.overlay(self.time)
    }
}

impl Member {
    fn put(&mut self, world: &mut World, t: f32, jump: bool) {
        let Some(mut at) = path(&self.times, &self.ways, &self.places, t) else {
            return;
        };
        let i = self.times.iter().rposition(|k| *k <= t);
        let before = path(&self.times, &self.ways, &self.places, t - STEP).unwrap_or(at);
        let cut = i.is_some_and(|i| self.ways[i] == Way::Cut && self.times[i] > t - STEP);
        let jump = jump || cut;
        let turn = if self.walks {
            let speed = if jump {
                path(&self.times, &self.ways, &self.places, t + STEP).unwrap_or(at) - at
            } else {
                at - before
            } / STEP;
            let flat = speed.with_y(0.0);
            let wanted = if flat.length() > 0.12 * self.tall.max(0.1) {
                Some(flat.x.atan2(flat.z))
            } else {
                i.filter(|i| self.turned[*i]).map(|i| yaw_of(self.turns[i]))
            };
            if let Some(to) = wanted {
                use std::f32::consts::{PI, TAU};
                let by = (to - self.yaw + PI).rem_euclid(TAU) - PI;
                self.yaw += by * if jump { 1.0 } else { 1.0 - (-STEP * 8.0).exp() };
            }
            // Up to half a metre above or below the path, people stand on whatever is there.
            let id = self.id as u128;
            let down = world.ray(at, Vec3::NEG_Y, self.tall * 0.5 + 0.5, |d| {
                d == id || d == PLAYER
            });
            let lift = down
                .map_or(0.0, |h| self.tall * 0.5 - h.distance)
                .clamp(-0.5, 0.5);
            self.lift += (lift - self.lift)
                * if jump {
                    1.0
                } else {
                    1.0 - (-STEP * 14.0).exp()
                };
            at.y += self.lift;
            Quat::from_rotation_y(self.yaw)
        } else {
            match i {
                Some(i) if i + 1 < self.times.len() && self.ways[i + 1] != Way::Cut => {
                    let u = ((t - self.times[i]) / (self.times[i + 1] - self.times[i]).max(1e-5))
                        .clamp(0.0, 1.0);
                    let u = if self.ways[i + 1] == Way::Smooth {
                        u * u * (3.0 - 2.0 * u)
                    } else {
                        u
                    };
                    self.turns[i].slerp(self.turns[i + 1], u)
                }
                Some(i) => self.turns[i],
                None => self.turns[0],
            }
        };
        world.set_pose(self.id, at, turn, jump);
    }

    fn act(&self, world: &mut World, act: &Act) {
        let Some(i) = world.at(self.id) else { return };
        let (t, o) = (&mut world.things[i], &mut world.scene.objects[i]);
        let Some(m) = t.mover.as_deref_mut() else {
            return;
        };
        if act.seconds > 0.0 || act.name.is_empty() {
            m.motion.stop();
            o.animation = if act.name.is_empty() {
                self.animation.clone()
            } else {
                Some(act.name.clone()).filter(|n| n == "none" || m.rig.find(n).is_some())
            };
        } else {
            o.animation = self.animation.clone();
            // A model that has no such animation goes on as it was. The editor shows that.
            let _ = m.motion.play(&m.rig, &act.name, 1.0, act.hold);
        }
    }

    fn look(&self, world: &mut World, name: Option<&str>) {
        let Some(i) = world.at(self.id) else { return };
        let model = world.scene.objects[i]
            .model
            .as_deref()
            .and_then(|m| world.library.find(m));
        let faces = model.map_or(vec![], |m| world.library.models[m].1.faces());
        let face = name
            .and_then(|n| faces.iter().position(|f| f.eq_ignore_ascii_case(n)))
            .map(|f| f as u8);
        if let Some(m) = world.things[i].mover.as_deref_mut() {
            m.motion.face = face;
            world.changed = true;
        }
    }

    /// Animations and faces are their own again.
    fn rest(&self, world: &mut World) {
        let Some(i) = world.at(self.id) else { return };
        world.scene.objects[i].animation = self.animation.clone();
        if let Some(m) = world.things[i].mover.as_deref_mut() {
            m.motion.stop();
            m.motion.face = self.face;
        }
    }
}

fn stamp() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A scene that shows one of its cutscenes without being played: for the editor, and for pictures of single moments.
pub struct Preview {
    /// Another number whenever it shows something else.
    pub stamp: u64,
    pub world: World,
    pub run: Run,
    spare: f32,
}

impl Preview {
    pub fn new(scene: &Scene, library: Rc<crate::assets::Library>, name: &str) -> Option<Self> {
        let cut = scene.cutscenes.iter().find(|c| c.name == name)?;
        let mut world = World::new(scene, library);
        world.physics.step();
        prepare(&mut world);
        let run = Run::new(&mut world, cut, true);
        Some(Self {
            stamp: stamp(),
            world,
            run,
            spare: 0.0,
        })
    }
    /// Another version of the same cutscene, or another one, in the same world.
    pub fn change(&mut self, cut: &Cutscene) {
        for m in &self.run.cast {
            m.rest(&mut self.world);
            self.world.set_pose(m.id, m.first.0, m.first.1, true);
            if m.only_here
                && let Some(o) = self.world.scene.get_mut(m.id)
            {
                o.visible = false;
            }
        }
        let time = self.run.time;
        self.run = Run::new(&mut self.world, cut, true);
        self.run.seek(&mut self.world, time);
        self.stamp = stamp();
    }
    pub fn seek(&mut self, to: f32) {
        self.stamp = stamp();
        self.spare = 0.0;
        self.run.seek(&mut self.world, to);
    }
    /// Let time go on. Returns whether it isn't over yet.
    pub fn play(&mut self, dt: f32) -> bool {
        self.stamp = stamp();
        self.spare = (self.spare + dt).min(0.5);
        while self.spare >= STEP {
            self.spare -= STEP;
            if !self.run.ahead(&mut self.world) {
                return false;
            }
        }
        true
    }
    pub fn view(&self) -> Option<View> {
        self.run.view(&self.world, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Library;
    use crate::scene::{Object, Shape};

    fn stage() -> (Scene, Rc<Library>) {
        let mut library = Library::default();
        let model = crate::character::Character::default().make().unwrap();
        let size = model.size.to_array();
        library.models.push(("someone".into(), model));
        let mut scene = Scene::default();
        scene.add(Object {
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        scene.add(Object {
            name: "Hero".into(),
            shape: Shape::Model,
            model: Some("someone".into()),
            size,
            position: [0.0, size[1] * 0.5, 0.0],
            ..Default::default()
        });
        scene.add(Object {
            name: "Gate".into(),
            position: [5.0, 1.0, 0.0],
            ..Default::default()
        });
        let y = size[1] * 0.5;
        scene.cutscenes.push(Cutscene {
            seconds: 4.0,
            camera: vec![
                Shot {
                    eye: [0.0, 1.0, 9.0],
                    look: Some(2),
                    ..Default::default()
                },
                Shot {
                    at: 2.0,
                    eye: [4.0, 1.0, 9.0],
                    fov: 30.0,
                    look: Some(2),
                    ..Default::default()
                },
                Shot {
                    at: 3.0,
                    eye: [-5.0, 3.0, 0.0],
                    way: Way::Cut,
                    ..Default::default()
                },
            ],
            actors: vec![
                Actor {
                    object: 2,
                    path: vec![
                        Stand {
                            at: 1.0,
                            position: [0.0, y, 0.0],
                            ..Default::default()
                        },
                        Stand {
                            at: 3.0,
                            position: [4.0, y, 0.0],
                            ..Default::default()
                        },
                    ],
                    animations: vec![Act {
                        at: 3.2,
                        name: "Wave".into(),
                        ..Default::default()
                    }],
                    faces: vec![Mood {
                        at: 0.5,
                        name: "happy".into(),
                    }],
                    ..Default::default()
                },
                Actor {
                    object: 3,
                    only_here: true,
                    path: vec![Stand {
                        at: 2.0,
                        position: [5.0, 3.0, 0.0],
                        rotation: Some([0.0, 90.0, 0.0]),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            words: vec![Words {
                at: 1.0,
                seconds: 1.0,
                who: "Aki".into(),
                text: "Hello".into(),
            }],
            ..Default::default()
        });
        (scene, Rc::new(library))
    }

    #[test]
    fn paths_are_smooth_and_never_go_too_far() {
        let (times, smooth) = ([0.0, 1.0, 2.0, 4.0], [Way::Smooth; 4]);
        let values = [0.0, 2.0, 2.0, -1.0].map(|x| Vec3::new(x, 0.0, 0.0));
        let at = |t: f32| path(&times, &smooth, &values, t).unwrap().x;
        for (t, v) in times.iter().zip(values) {
            assert!((at(*t) - v.x).abs() < 1e-5);
        }
        let all: Vec<f32> = (0..=400).map(|i| at(i as f32 * 0.01)).collect();
        assert!(
            all.iter().all(|v| (-1.0..=2.0).contains(v)),
            "never past a key"
        );
        assert!(
            all.windows(3)
                .all(|w| (w[2] - 2.0 * w[1] + w[0]).abs() < 0.002),
            "no jerks"
        );
        assert!(at(0.05) < 0.03 && at(-1.0) == 0.0 && at(9.0) == -1.0);
        let ways = [Way::Smooth, Way::Straight, Way::Cut, Way::Smooth];
        let at = |t: f32| path(&times, &ways, &values, t).unwrap().x;
        assert!((at(0.25) - 0.5).abs() < 1e-5 && at(1.99) == 2.0);
        assert!(path(&[], &[], &[], 1.0).is_none());
    }

    #[test]
    fn a_moment_looks_the_same_however_one_gets_there() {
        let (scene, library) = stage();
        let feet = |p: &Preview| {
            let t = &p.world.things[p.world.at(2).unwrap()];
            let m = t.mover.as_ref().unwrap();
            (
                t.new,
                m.motion.playing(&m.rig).map(str::to_string),
                m.motion.face,
            )
        };
        let mut played = Preview::new(&scene, library.clone(), "intro").unwrap();
        for (until, doing) in [(2.0, "Walk"), (3.6, "Wave")] {
            while played.run.time < until - STEP * 0.5 {
                played.play(STEP);
            }
            let mut sought = Preview::new(&scene, library.clone(), "intro").unwrap();
            sought.seek(4.0);
            sought.seek(until);
            let (a, b) = (feet(&played), feet(&sought));
            assert!(
                a.0.0.distance(b.0.0) < 0.01 && a.0.1.angle_between(b.0.1) < 0.05,
                "{until}: {a:?} {b:?}"
            );
            assert!(
                a.1 == b.1 && a.1.as_deref() == Some(doing) && a.2 == b.2 && a.2.is_some(),
                "{until}: {a:?} {b:?}"
            );
            let (v, w) = (played.view().unwrap(), sought.view().unwrap());
            assert!(v.eye.distance(w.eye) < 0.01 && v.rot.angle_between(w.rot) < 0.01);
        }
        // They look where they go, and the camera at them until the cut.
        played.seek(2.0);
        let (at, turn) = feet(&played).0;
        assert!(
            (turn * Vec3::Z).x > 0.95 && at.x > 1.5 && at.x < 2.5,
            "{at} {turn}"
        );
        let v = played.view().unwrap();
        assert!((v.rot * Vec3::NEG_Z).dot((at + Vec3::Y * 0.4 - v.eye).normalize()) > 0.99);
        played.seek(3.0);
        assert_eq!(played.view().unwrap().eye, Vec3::new(-5.0, 3.0, 0.0));
        let gate = played.world.object(3).unwrap();
        assert!(
            gate.visible
                && (gate.position[1] - 3.0).abs() < 1e-3
                && (gate.rotation[1] - 90.0).abs() < 0.1,
            "{gate:?}"
        );
        assert!(
            scene.cutscenes[0].overlay(1.5).words.is_some()
                && scene.cutscenes[0].overlay(2.5).words.is_none()
        );
    }

    #[test]
    fn wrong_ones_are_refused() {
        let ok = Cutscene::default();
        assert!(ok.check().is_ok());
        assert!(
            Cutscene {
                name: " ".into(),
                ..ok.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Cutscene {
                seconds: f32::NAN,
                ..ok.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Cutscene {
                camera: vec![Shot {
                    fov: 300.0,
                    ..Default::default()
                }],
                ..ok.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Cutscene {
                actors: vec![Actor::default(), Actor::default()],
                ..ok.clone()
            }
            .check()
            .is_err()
        );
        let text = serde_json::to_string(&stage().0).unwrap();
        assert_eq!(serde_json::from_str::<Scene>(&text).unwrap(), stage().0);
    }
}

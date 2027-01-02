//! What is seen and heard of the abilities of the player: the hands and what they hold, the effects and the sounds. It plays the events of
//! an `AbilityKit` by their names; what each one does comes from the file of the agent.
use crate::abilities::{AbilityKit, Kit};
use crate::assets::materials::read_materials;
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::{Curves, SoundEvent, read_event};
use crate::bots::draw::read_clip;
use crate::bots::pose::BotClip;
use crate::math::*;
use crate::render::ball_paint::{BallPaint, Sight};
use crate::render::model::{Coat, Model, Painter, Painting, Parts};
use crate::render::paint::{MARK_HANDS, MARK_WEAPON, read_paints, smooth_gradients};
use crate::render::renderer::Renderer;
use crate::skeleton::{Bone, Matrix, times, transform_point};
use crate::spike::view::{Ear, Frame, at_place, hide_behind, show_behind, skinned};
use crate::weapons::clip_pose::{LookSpring, eye_of, placed, play};
use crate::weapons::glows::WeaponEffects;
use crate::weapons::hands::{Hands, HandsPose, open_look};
use crate::weapons::particles::Particles;
use crate::weapons::particles_draw::Own;
use crate::weapons::weapon::{ARMS_EYE, WEAPON_FOV};
use std::collections::{BTreeMap, BTreeSet};
use std::mem::replace;
use std::path::Path;
use std::sync::Arc;

pub const VERSION: &[u8; 4] = b"TRJ4";
/// See the extractor of the original.
const IN_WORLD: i32 = 4;
/// Seconds a thrown knife takes to get there and stays on the wall: choices of the original.
const TRIP: f32 = 0.05;
const STAYS: f32 = 5.0;
/// FXC_Wushu_4_SmokeNearsight and its parent.
const IN_SMOKE: Sight = Sight {
    from: 250.0,
    fades: 100.0,
    ends: 400.0,
    turns: 175.0,
    color: [0.116971, 0.212231, 0.296138],
    deep: [0.171441, 0.250158, 0.300544],
};

fn facing(at: Vec3, way: Vec3) -> Matrix {
    let x = way * (1.0 / length(way).max(1e-3));
    let y = if x.z.abs() < 0.99 {
        vec3(-x.y, x.x, 0.0)
    } else {
        vec3(0.0, 1.0, 0.0)
    };
    let y = y * (1.0 / length(y));
    let z = cross(x, y);
    #[rustfmt::skip]
    let m = [x.x, x.y, x.z, 0.0, y.x, y.y, y.z, 0.0, z.x, z.y, z.z, 0.0, at.x, at.y, at.z, 1.0];
    m
}

struct Clip {
    name: String,
    enters: f32,
    leaves: f32,
    rate: f32,
    repeats: bool,
    arms: BotClip,
    /// It also moves what is held.
    held: Option<BotClip>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    Myself,
    Elsewhere,
}

struct Event {
    clip: String,
    from: From,
    stops: Vec<usize>,
    starts: Vec<usize>,
    ends: Vec<String>,
}

/// How what is held trails the camera: strength and damping, and change per second and degrees.
struct Trailing {
    springs: [[f32; 2]; 2],
    looks: [[f32; 2]; 2],
}

/// How a voice of a sound changes while it plays: cents, and volumes.
#[derive(Clone, Copy)]
struct Shape {
    bends: f32,
    straight: f32,
    turning: f32,
}

struct Sound {
    event: Arc<SoundEvent>,
    curves: Curves,
    shapes: Vec<Shape>,
}

/// What the agent says of its abilities, and how the game lets it be heard.
#[derive(Clone)]
pub struct Line {
    pub sound: Arc<SoundEvent>,
    pub priority: i32,
    /// Seconds before it.
    pub delay: f32,
    /// Seconds of waiting for the mouth to be free.
    pub patience: f32,
}

/// What the file of an agent has.
pub struct AbilityLook {
    coat: Arc<Coat>,
    /// Only bones, as `held`.
    arms: Model,
    held: Model,
    thing: Option<Model>,
    many: usize,
    sways: BTreeMap<String, Trailing>,
    clips: Vec<Clip>,
    events: BTreeMap<String, Event>,
    fx: WeaponEffects,
    sounds: Vec<Sound>,
    /// With the events that bring them.
    lines: Vec<(Vec<String>, Line)>,
    /// The events whose effects another one turns off.
    ended: BTreeSet<String>,
}

impl AbilityLook {
    /// Can run on a thread of its own.
    pub fn read(painting: &Painting, file: &Path) -> Result<Self> {
        let b = open_look(file, VERSION)?;
        Self::of(painting, &b[4..])
    }

    /// `b`: from after the version on.
    pub fn of(painting: &Painting, b: &[u8]) -> Result<Self> {
        let l = &mut FileReader::new(b);
        let (mut textures, mut mat) = read_materials(l)?;
        let materials = mat.len();
        let paints = read_paints(l, materials, textures.len())?;
        let arms = Model::only_bones(l, &painting.kit)?;
        let held = Model::only_bones(l, &painting.kit)?;
        let many = l.int()?.max(0) as usize;
        let thing = if l.flag()? {
            Some(Model::read(l, &painting.kit, materials)?)
        } else {
            None
        };
        let mut sways = BTreeMap::new();
        for _ in 0..l.count(36)? {
            let name = l.text()?;
            let (springs, looks) = (l.one()?, l.one()?);
            sways.insert(name, Trailing { springs, looks });
        }
        let mut clips = Vec::new();
        for _ in 0..l.count(24)? {
            clips.push(Clip {
                name: l.text()?,
                enters: l.float()?,
                leaves: l.float()?,
                rate: l.float()?.max(0.01),
                repeats: l.flag()?,
                arms: read_clip(l, arms.names.len(), 1)?,
                held: if l.flag()? {
                    Some(read_clip(l, held.names.len(), 1)?)
                } else {
                    None
                },
            });
        }
        let mut events = BTreeMap::new();
        for _ in 0..l.count(16)? {
            let name = l.text()?;
            let clip = l.text()?;
            let from = if l.int()? == 0 {
                From::Myself
            } else {
                From::Elsewhere
            };
            let mut list = || -> Result<Vec<usize>> {
                let all: Vec<i32> = l.list()?;
                let bad = |_| "bad sound of an ability".to_string();
                all.into_iter()
                    .map(|s| usize::try_from(s).map_err(bad))
                    .collect()
            };
            let (stops, starts) = (list()?, list()?);
            let ends = (0..l.count(4)?).map(|_| l.text()).collect::<Result<_>>()?;
            let e = Event {
                clip,
                from,
                stops,
                starts,
                ends,
            };
            events.insert(name, e);
        }
        let fx = WeaponEffects::read(l, Some(&painting.kit), materials, false)?;
        let mut sounds = Vec::new();
        for _ in 0..l.count(8)? {
            let mut e = read_event(l)?;
            let (mut curves, mut shapes) = (Curves::new(), Vec::new());
            e.goes = l.float()?;
            for s in &mut e.voices {
                (s.quieter, s.louder) = (l.float()?, l.float()?);
                curves.push(l.many(41)?);
                s.enters = l.float()?;
                let [bends, straight, turning] = l.one()?;
                shapes.push(Shape {
                    bends,
                    straight,
                    turning,
                });
            }
            sounds.push(Sound {
                event: Arc::new(e),
                curves,
                shapes,
            });
        }
        let mut lines = Vec::new();
        for _ in 0..l.count(8)? {
            let of = (0..l.count(4)?).map(|_| l.text()).collect::<Result<_>>()?;
            let priority = l.int()?;
            let (delay, patience) = (l.float()?, l.float()?);
            let mut e = read_event(l)?;
            for s in &mut e.voices {
                (s.quieter, s.louder) = (l.float()?, l.float()?);
            }
            let line = Line {
                sound: Arc::new(e),
                priority,
                delay,
                patience,
            };
            lines.push((of, line));
        }
        let all = || events.values();
        if all().any(|e| e.stops.iter().chain(&e.starts).any(|s| *s >= sounds.len())) {
            return Err("bad sound of an ability".into());
        }
        let ended = all().flat_map(|e| e.ends.iter().cloned()).collect();
        for (m, p) in mat.iter_mut().zip(&paints) {
            if m.mode == 0 && p.is_some() {
                m.mode = 3;
            }
        }
        smooth_gradients(&mut textures, &paints);
        Ok(Self {
            coat: Arc::new(Coat::new(painting, mat, &textures, &paints)),
            arms,
            held,
            thing: thing.filter(|t| !t.sections.is_empty()),
            many,
            sways,
            clips,
            events,
            fx,
            sounds,
            lines,
            ended,
        })
    }

    fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    /// The first word of the clips of what is in the hands.
    fn holding(&self, kit: &Kit, now: Option<usize>) -> &'static str {
        if kit.ammo >= 0 {
            "held"
        } else if now.is_some_and(|k| self.clips[k].name.starts_with("smoke")) {
            "smoke"
        } else {
            ""
        }
    }
}

/// How the player moves, for the whole poses of what is held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Going {
    #[default]
    Still,
    Jumping,
    Landing,
    Walking,
    Running,
}
const WAYS: usize = 5;

/// What the hands do besides: how the player moves and how the camera turns.
struct Sway {
    springs: [LookSpring; 2],
    /// Of each pose, on the arms and on what they hold.
    weight: [[[f32; 4]; 2]; 2],
    looked: [f32; 2],
    still: f32,
    steps: f32,
    in_air: f32,
    since_ground: f32,
    air: f32,
    moves: f32,
    slow: f32,
    /// The ground.
    off: bool,
    way: Going,
    /// Of what is held.
    ways: [f32; WAYS],
    ways_from: [f32; WAYS],
    since_way: f32,
}

impl Default for Sway {
    fn default() -> Self {
        Self {
            springs: Default::default(),
            weight: Default::default(),
            looked: [0.0; 2],
            still: 0.0,
            steps: 0.0,
            in_air: 0.0,
            since_ground: 99.0,
            air: 0.0,
            moves: 0.0,
            slow: 0.0,
            off: false,
            way: Going::Still,
            ways: [1.0, 0.0, 0.0, 0.0, 0.0],
            ways_from: [1.0, 0.0, 0.0, 0.0, 0.0],
            since_way: 99.0,
        }
    }
}

/// How the player moves now.
#[derive(Clone, Copy, Debug)]
pub struct Walks {
    /// The share of the speed.
    pub pace: f32,
    /// Or crouched.
    pub slowly: bool,
    pub on_ground: bool,
}

struct Flight {
    which: i32,
    from: Vec3,
    to: Vec3,
    t: f32,
    launched: bool,
    sticks: bool,
}

/// What goes on in the world.
struct Sounding {
    sound: usize,
    id: i32,
    at: Vec3,
}

pub struct AbilityView {
    pub look: Arc<AbilityLook>,
    /// Whoever reads them empties the list.
    pub said: Vec<Line>,
    pi: Painter,
    world: Particles,
    mine: Particles,
    held: Particles,
    hands_pose: HandsPose,
    fog: Option<BallPaint>,
    now: Option<usize>,
    next: Option<usize>,
    t: f32,
    sway: Sway,
    drawn: bool,
    new_sway: bool,
    pace: f32,
    /// What they were when the clip began, and are.
    arms_from: Vec<Bone>,
    arms: Vec<Bone>,
    held_from: Vec<Bone>,
    held_pose: Vec<Bone>,
    /// Of each thing that is held, in the world.
    places: Vec<Matrix>,
    /// From where the last one was thrown, seen from the eye.
    left: Vec3,
    flights: Vec<Flight>,
    sounding: Vec<Sounding>,
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

fn mix_all(to: &mut [Bone], from: &[Bone], k: f32) {
    // from `from` to what it is now
    for (to, from) in to.iter_mut().zip(from) {
        *to = from.mix(to, k);
    }
}

/// Inside a smoke only what is near is seen. What is in the hands is drawn after it.
fn hide_far(fog: &mut Option<BallPaint>, v: &mut Renderer, f: &Frame, kit: &Kit) -> bool {
    let inside = kit.clouds.iter().any(|c| {
        let d = c.center - f.cam.eye;
        dot(d, d) < c.radius() * c.radius()
    });
    if inside {
        let fog = fog.get_or_insert_with(|| BallPaint::new(v));
        fog.sight(v, f.cam, &IN_SMOKE);
    }
    inside
}

/// The sounds that change while they play: what is in the air with its turns, and the glide with those of the player.
fn shape(d: &AbilityLook, sounding: &[Sounding], kit: &Kit, sound: &mut dyn Speaker) {
    let fill = |s: usize, bend: f32| -> (Vec<f32>, Vec<f32>) {
        let of = |q: &Shape| {
            let gain = q.straight + (q.turning - q.straight) * kit.turning;
            (gain, q.bends * bend)
        };
        d.sounds[s].shapes.iter().map(of).unzip()
    };
    for s in sounding {
        if let Some(t) = kit.thrown.iter().find(|t| t.id == s.id) {
            let bend = clamp(t.yawing, -1.0, 1.0) + clamp(t.pitching, -1.0, 1.0);
            let (gains, cents) = fill(s.sound, bend);
            sound.shape(&d.sounds[s.sound].event, &gains, &cents, s.id);
        }
    }
    for (k, s) in d.sounds.iter().enumerate() {
        if s.shapes.iter().any(|q| q.straight != q.turning) {
            let (gains, cents) = fill(k, 0.0);
            sound.shape(&s.event, &gains, &cents, 0);
        }
    }
}

fn draw_flights(
    pi: &mut Painter,
    v: &mut Renderer,
    d: &AbilityLook,
    flights: &[Flight],
    translucent: bool,
) {
    let Some(thing) = &d.thing else { return };
    for n in flights.iter().filter(|n| n.launched) {
        let way = n.to - n.from;
        let at = facing(n.from + way * (n.t / TRIP).min(1.0), way);
        let parts = Parts {
            translucent,
            ..Default::default()
        };
        pi.draw(v, thing, &[at], &d.coat, &at, parts);
    }
}

impl AbilityView {
    /// Of one agent; another one has another.
    pub fn new(painting: &Arc<Painting>, look: Arc<AbilityLook>) -> Self {
        let mut world = Particles::default();
        world.prepare(&look.fx, &look.coat);
        Self {
            look,
            said: Vec::new(),
            pi: Painter::new(painting),
            world,
            mine: Particles::default(),
            held: Particles::default(),
            hands_pose: HandsPose::default(),
            fog: None,
            now: None,
            next: None,
            t: 0.0,
            sway: Sway::default(),
            drawn: false,
            new_sway: true,
            pace: 0.0,
            arms_from: Vec::new(),
            arms: Vec::new(),
            held_from: Vec::new(),
            held_pose: Vec::new(),
            places: Vec::new(),
            left: Vec3::default(),
            flights: Vec::new(),
            sounding: Vec::new(),
        }
    }

    fn start(&mut self, c: Option<usize>) {
        self.arms_from.clone_from(&self.arms);
        self.held_from.clone_from(&self.held_pose);
        self.now = c;
        let d = &self.look;
        self.next = c.and_then(|c| d.clip(&format!("{}.hold", d.clips[c].name)));
        self.t = 0.0;
    }

    /// Stops what goes on, and forgets what was happening.
    pub fn quiet(&mut self, sound: &mut dyn Speaker) {
        for e in self.look.events.values() {
            for &s in &e.stops {
                sound.stop(&self.look.sounds[s].event);
            }
        }
        for p in [&mut self.world, &mut self.mine, &mut self.held] {
            p.clear();
        }
        (self.now, self.next) = (None, None);
        self.flights.clear();
        self.sounding.clear();
    }

    fn turn_off(&mut self, name: &str, id: i32) {
        self.mine.turn_off(name);
        self.held.turn_off(name);
        self.world.turn_off(&format!("{name}@{}", id % IN_WORLD));
    }

    fn effect(&mut self, name: &str, id: i32, at: Vec3) {
        let d = &self.look;
        let there = format!("{name}@{}", id % IN_WORLD);
        let of: Vec<&str> =
            d.fx.file
                .places
                .iter()
                .filter(|p| p.action == name)
                .map(|p| &*p.point)
                .collect();
        if of.contains(&"Held") {
            self.held.bind(&d.fx, &d.coat, name, false, [0.0; 3]);
        }
        if of.iter().any(|p| !["Held", "Ground"].contains(p)) {
            self.mine.bind(&d.fx, &d.coat, name, false, [0.0; 3]);
        }
        if of.contains(&"Ground") {
            self.world.bind(&d.fx, &d.coat, name, false, [0.0; 3]);
        }
        self.world
            .release(&d.fx, &d.coat, &there, &at_place(at), id, true);
        if d.ended.contains(name) {
            self.held.keep(name);
            self.mine.keep(name);
            self.world.keep(&there);
        }
    }

    pub fn play(
        &mut self,
        event: &str,
        sound: &mut dyn Speaker,
        ear: &Ear,
        id: i32,
        at: Vec3,
        strength: f32,
    ) {
        match event {
            "reset" => return self.quiet(sound),
            "down" => return self.start(None),
            _ => {}
        }
        self.effect(event, id, at);
        let look = self.look.clone();
        let d = &*look;
        for (events, line) in &d.lines {
            if events.iter().any(|e| e == event) {
                self.said.push(line.clone());
            }
        }
        let Some(e) = d.events.get(event) else {
            return;
        };
        if !e.clip.is_empty() {
            self.start(d.clip(&e.clip));
        }
        for n in &e.ends {
            self.turn_off(n, id);
        }
        for &s in &e.stops {
            // the same sound of another one, somewhere else, goes on
            let which = if e.from == From::Myself { 0 } else { id };
            self.sounding.retain(|q| q.sound != s || q.id != which);
            sound.stop_one(&d.sounds[s].event, which);
        }
        for &s in &e.starts {
            let q = &d.sounds[s];
            if e.from == From::Myself {
                sound.play_at(&q.event, 0.0, true, strength);
            } else {
                let (dist, side) = (ear.distance(at), (ear.side)(at));
                sound.play_followed(&q.event, &q.curves, dist, side, 0.0, id);
                self.sounding.push(Sounding { sound: s, id, at });
            }
        }
    }

    /// What was held goes there, and stays when it hits a wall.
    pub fn flies(&mut self, which: i32, to: Vec3, sticks: bool) {
        if self.flights.len() > 40 {
            self.flights.remove(0);
        }
        self.flights.push(Flight {
            which,
            from: Vec3::default(),
            to,
            t: 0.0,
            launched: false,
            sticks,
        });
    }

    /// Once per frame. `alpha`: between the last two steps.
    pub fn update(
        &mut self,
        kit: &mut dyn AbilityKit,
        sound: &mut dyn Speaker,
        ear: &Ear,
        alpha: f32,
    ) {
        let kit = kit.kit_mut();
        let events = std::mem::take(&mut kit.events);
        if !replace(&mut self.drawn, false) {
            self.new_sway = true;
        }
        for e in events {
            self.play(e.name, sound, ear, e.id, e.at, e.strength);
        }
        self.world.carry(&|id| {
            let t = kit.thrown.iter().find(|t| t.id == id)?;
            Some(facing(t.before + (t.pos - t.before) * alpha, t.vel))
        });
        let d = &self.look;
        for s in &mut self.sounding {
            for t in kit.thrown.iter().filter(|t| t.id == s.id) {
                s.at = t.pos;
            }
            let q = &d.sounds[s.sound];
            let (dist, side) = (ear.distance(s.at), (ear.side)(s.at));
            sound.follow(&q.event, &q.curves, dist, side, s.id);
        }
        shape(d, &self.sounding, kit, sound);
        if self.sounding.len() > 24 {
            self.sounding.remove(0);
        }
    }

    /// What flies in the world: first, before the glass of the map.
    pub fn draw_solid(&mut self, v: &mut Renderer, f: &Frame) {
        for n in self.flights.iter_mut().filter(|n| n.launched) {
            n.t += f.dt;
        }
        self.flights
            .retain(|n| n.t <= if n.sticks { STAYS } else { TRIP });
        if self.flights.is_empty() {
            return;
        }
        let pi = &mut self.pi;
        f.begin(v, pi, f.cam, 0.0);
        pi.originals.mark = 0;
        draw_flights(pi, v, &self.look, &self.flights, false);
    }

    /// The rest of what is in the world.
    pub fn draw(&mut self, v: &mut Renderer, f: &Frame, kit: &Kit, feet: Vec3) {
        let look = self.look.clone();
        let d = &*look;
        let eye = eye_of(f.cam);
        self.world.step(f.dt, 0, &|_| Some(at_place(feet)), &eye);
        let fog = &mut self.fog;
        if self.world.count() == 0 && self.flights.is_empty() {
            hide_far(fog, v, f, kit);
            return;
        }
        let pi = &mut self.pi;
        f.begin(v, pi, f.cam, 0.0);
        pi.originals.mark = 0;
        show_behind(v, pi);
        draw_flights(pi, v, d, &self.flights, true);
        self.world.warm(v, pi);
        // the opaque wall of the smoke fades with everything else that is far; what is translucent in it does not
        let mut faded = false;
        self.world.draw(v, pi, f.cam, &[], &mut |o, v, pi| {
            if o == Own::Between {
                faded = true;
                if hide_far(fog, v, f, kit) {
                    show_behind(v, pi);
                }
            }
        });
        if !faded {
            hide_far(fog, v, f, kit);
        }
        hide_behind(pi);
    }

    /// As in the program of the arms (FP_Core_AnimGraph), the same one of the weapons: see `Weapon::apply_sway` and `Weapon::update`.
    fn moves(&mut self, f: &Frame, kit: &Kit, w: Walks) {
        let s = &mut self.sway;
        let now = [f.cam.yaw / DEGREES, f.cam.tilt / DEGREES];
        if replace(&mut self.new_sway, false) {
            *s = Sway {
                looked: now,
                off: !w.on_ground,
                ..Default::default()
            };
        }
        let mut turned = [0, 1].map(|e| remainder(now[e] - s.looked[e], 360.0));
        s.looked = now;
        if f.left_handed {
            turned[0] = -turned[0]; // see `Weapon::apply_sway`
        }
        let d = &*self.look;
        if let Some(q) = d.sways.get(d.holding(kit, self.now)) {
            for i in 0..2 {
                let ([strength, damping], [limit, degrees]) = (q.springs[i], q.looks[i]);
                s.springs[i].step(turned, strength, damping, f.dt);
                // AB_Wushu_S0_AnimGraph: what is held follows half of it
                for (weight, much) in s.weight[i].iter_mut().zip([1.0, 0.5]) {
                    s.springs[i].show(weight, limit, degrees, f.dt, much);
                }
            }
        }
        if s.off == w.on_ground {
            s.off = !w.on_ground;
            if s.off {
                s.in_air = 0.0;
            } else {
                s.since_ground = if s.in_air > 0.15 { 0.0 } else { 99.0 };
            }
        }
        let to = |x: &mut f32, on: bool, span: f32| {
            *x = clamp(*x + if on { f.dt } else { -f.dt } / span, 0.0, 1.0);
        };
        let going = w.on_ground && w.pace > 0.02;
        let stepping = s.ways[Going::Walking as usize] + s.ways[Going::Running as usize];
        if going && s.moves <= 0.0 && stepping <= 0.0 {
            s.steps = 0.0;
        }
        s.in_air += f.dt;
        s.since_ground += f.dt;
        s.still += f.dt;
        s.steps += f.dt;
        to(&mut s.air, s.off, 0.1);
        to(&mut s.moves, going, 0.3);
        to(&mut s.slow, w.slowly, 0.3);
        // what is held has whole poses, one for each way of moving, .3 s from one to another
        let lands = d.clip("held.jumpland").map(|c| {
            let held = d.clips[c].held.as_ref();
            held.map_or(1.0, |h| h.dur)
        });
        let way = if s.off {
            Going::Jumping
        } else if lands.is_some_and(|dur| s.since_ground < dur) {
            Going::Landing
        } else if !going {
            Going::Still
        } else if w.slowly {
            Going::Walking
        } else {
            Going::Running
        };
        if way != s.way {
            s.way = way;
            s.ways_from = s.ways;
            s.since_way = 0.0;
        }
        s.since_way += f.dt;
        let much = smooth((s.since_way / 0.3).min(1.0));
        for i in 0..WAYS {
            let to = if i == way as usize { 1.0 } else { 0.0 };
            s.ways[i] = s.ways_from[i] + (to - s.ways_from[i]) * much;
        }
    }

    /// Over what the hands do, and not under it: throwing a knife, they go on running, falling and trailing the camera.
    fn besides(&self, kit: &Kit, arms: &mut [Bone], things: &mut [Bone]) {
        let d = &*self.look;
        let s = &self.sway;
        let held = d.holding(kit, self.now);
        if held.is_empty() {
            return;
        }
        let clip = |name: &str| d.clip(&format!("{held}.{name}")).map(|c| &d.clips[c]);
        let mut add = |name: &str, t: f32, repeats: bool, weight: f32| {
            if let Some(c) = clip(name) {
                play(&d.arms, &c.arms, t, repeats, weight, arms);
            }
        };
        let steps = smooth(s.moves) * clamp(self.pace, 0.0, 1.0);
        add("idle", s.still, true, 1.0 - steps);
        add("run", s.steps, true, steps * (1.0 - s.slow));
        add("walk", s.steps, true, steps * s.slow);
        add("jump", s.in_air, false, s.air);
        if let Some(c) = clip("jumpland").filter(|c| !s.off && s.since_ground < c.arms.dur) {
            let left = clamp((c.arms.dur - s.since_ground) / 0.15, 0.0, 1.0);
            add("jumpland", s.since_ground, false, left.min(1.0 - s.air));
        }
        for (i, aim) in ["aim", "aim2"].into_iter().enumerate() {
            for (e, to) in "EWNS".chars().enumerate() {
                let Some(c) = clip(&format!("{aim}.{to}")) else {
                    continue;
                };
                let [on_arms, on_held] = &s.weight[i];
                play(&d.arms, &c.arms, 0.0, false, on_arms[e], arms);
                if let Some(held) = &c.held {
                    play(&d.held, held, 0.0, false, on_held[e], things);
                }
            }
        }
    }

    /// What was thrown leaves from where it was in the last image: after a kill the hands are already taking out others.
    fn launch(&mut self, f: &Frame, eye: &Matrix) {
        let axis = |k: usize| vec3(eye[k], eye[k + 1], eye[k + 2]);
        let (ex, ey, ez) = (axis(0), axis(4), axis(8));
        let d = &*self.look;
        let tracer = d.fx.file.places.iter();
        let tracer = tracer.enumerate().find(|p| p.1.action == names::TRACER);
        for n in &mut self.flights {
            if replace(&mut n.launched, true) || self.places.is_empty() {
                continue;
            }
            let last = self.places.len() as i32 - 1;
            let p = &self.places[(n.which - 1).clamp(0, last) as usize];
            let p = vec3(p[12], p[13], p[14]) - f.cam.eye;
            // it is seen through another lens: the point of the world that shows in the same place
            #[allow(clippy::excessive_precision)]
            let half = |fov: f32| (fov * 0.00872664626).tan();
            let k = half(f.cam.fov_h) / half(WEAPON_FOV);
            n.from = f.cam.eye + ex * dot(p, ex) + ey * (dot(p, ey) * k) + ez * (dot(p, ez) * k);
            self.left = vec3(dot(p, ex), dot(p, ey), dot(p, ez));
            if let Some((place, _)) = tracer {
                self.world.trace(&d.fx, &d.coat, place, n.from, n.to, 0);
            }
        }
    }

    /// Of the arms and of what they hold, before what the movement adds.
    fn pose(&self, kit: &Kit) -> (Vec<Bone>, Vec<Bone>) {
        let d = &*self.look;
        let s = &self.sway;
        // under it all, what the hands do while they only hold
        let (mut arms, mut things) = (d.arms.base.clone(), d.held.base.clone());
        let holds = (kit.ammo >= 0).then(|| d.clip("held")).flatten();
        if let Some(c) = holds {
            play(&d.arms, &d.clips[c].arms, s.still, true, 1.0, &mut arms);
            let mut sum = 0.0;
            for (name, way, t, repeats) in [
                ("held", Going::Still, s.still, true),
                ("held.walk", Going::Walking, s.steps, true),
                ("held.run", Going::Running, s.steps, true),
                ("held.jump", Going::Jumping, s.in_air, false),
                ("held.jumpland", Going::Landing, s.since_ground, false),
            ] {
                let held = d.clip(name).and_then(|c| d.clips[c].held.as_ref());
                let w = s.ways[way as usize];
                let Some(held) = held.filter(|_| w > 0.0) else {
                    continue;
                };
                let mut own = d.held.base.clone();
                play(&d.held, held, t, repeats, 1.0, &mut own);
                sum += w;
                for (to, own) in things.iter_mut().zip(&own) {
                    *to = to.mix(own, w / sum);
                }
            }
        }
        if let Some(c) = self.now.map(|c| &d.clips[c]) {
            let ends = if c.repeats || kit.ammo < 0 || c.leaves <= 0.0 {
                1.0
            } else {
                clamp((c.arms.dur - self.t) / (c.leaves * c.rate), 0.0, 1.0)
            };
            let put = |b: &BotClip, m: &Model, pose: &mut [Bone]| {
                let mut own = m.base.clone();
                play(m, b, self.t, c.repeats, 1.0, &mut own);
                for (to, own) in pose.iter_mut().zip(&own) {
                    *to = to.mix(own, ends);
                }
            };
            put(&c.arms, &d.arms, &mut arms);
            if let Some(held) = &c.held {
                put(held, &d.held, &mut things);
            }
            let much = if c.enters > 0.0 {
                clamp(self.t / (c.enters * c.rate), 0.0, 1.0)
            } else {
                1.0
            };
            if much < 1.0 {
                if self.arms_from.len() == arms.len() {
                    mix_all(&mut arms, &self.arms_from, much);
                }
                if self.held_from.len() == things.len() {
                    mix_all(&mut things, &self.held_from, much);
                }
            }
        }
        (arms, things)
    }

    pub fn draw_hands(
        &mut self,
        v: &mut Renderer,
        f: &Frame,
        hands: &Arc<Hands>,
        kit: &Kit,
        walks: Walks,
    ) {
        let look = self.look.clone();
        let d = &*look;
        self.drawn = true;
        self.pace = walks.pace;
        self.moves(f, kit, walks);
        self.t += f.dt * self.now.map_or(1.0, |c| d.clips[c].rate);
        if let Some(c) = self.now.map(|c| &d.clips[c])
            && !c.repeats
            && self.t >= c.arms.dur
        {
            if self.next.is_some() {
                self.start(self.next);
            } else if kit.ammo >= 0 {
                self.start(None);
            }
        }
        let eye = eye_of(f.cam);
        self.launch(f, &eye);
        let (mut arms, mut things) = self.pose(kit);
        self.arms.clone_from(&arms);
        self.held_pose.clone_from(&things);
        self.besides(kit, &mut arms, &mut things);

        let pi = &mut self.pi;
        f.begin_hands(v, pi);
        let (in_hand, body) = (f.in_hand(), f.body());
        let posed = placed(&d.arms, &arms);
        let g = self.hands_pose.of(hands, &d.arms, &posed, &body, f.dt);
        let of_hands = skinned(&hands.model, g, &body);

        // each thing on its own bone, in front of the camera of the arms
        let camera = d.arms.bone("Camera");
        let camera = camera.map_or(at_place(vec3(0.0, 0.0, ARMS_EYE)), |b| posed[b]);
        let socket = times(&camera, &body);
        let bones = placed(&d.held, &things);
        let on = |k| {
            times(
                &bones[d.held.bone(&format!("Knife{k}")).unwrap_or(0)],
                &socket,
            )
        };
        self.places.clear();
        self.places.extend((1..=d.many).map(on));
        let mut from = in_hand;
        let at = transform_point(self.left, &eye);
        from[12..15].copy_from_slice(&[at.x, at.y, at.z]);
        self.held.step(f.dt, 0, &|_| Some(from), &eye);
        // the ones already thrown
        let gone = usize::try_from(kit.ammo).map_or(d.many, |left| d.many.saturating_sub(left));
        for translucent in [false, true] {
            if translucent {
                show_behind(v, pi);
            }
            let parts = Parts {
                translucent,
                ..Default::default()
            };
            pi.originals.mark = MARK_HANDS;
            pi.draw(v, &hands.model, &of_hands, &hands.coat, &body, parts);
            pi.originals.mark = MARK_WEAPON;
            if let Some(thing) = &d.thing {
                for at in &self.places[gone..] {
                    pi.draw(v, thing, &[*at], &d.coat, at, parts);
                }
            }
        }
        self.held.draw(v, pi, f.cam, &[], &mut |_, _, _| {});
        hide_behind(pi);
    }

    /// On the eyes of the player, over the hands.
    pub fn draw_over(&mut self, v: &mut Renderer, f: &Frame) {
        let eye = eye_of(f.cam);
        self.mine.step(f.dt, 0, &|_| Some(eye), &eye);
        if self.mine.count() == 0 {
            return;
        }
        let pi = &mut self.pi;
        // through the same lens as the hands: their edges are out of the screen
        f.begin_hands(v, pi);
        pi.originals.mark = 0;
        show_behind(v, pi);
        self.mine.draw(v, pi, f.cam, &[], &mut |_, _, _| {});
        hide_behind(pi);
    }

    /// For the tests: what is playing.
    pub fn list(&self) -> String {
        let name = self.now.map_or("-", |c| &self.look.clips[c].name);
        let (world, mine, held) = (self.world.list(), self.mine.list(), self.held.list());
        format!(
            "clip {name} {}; world {world}; eyes {mine}; hands {held}",
            self.t
        )
    }
}

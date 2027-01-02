//! The running game: its own copy of the scene, and physics for everything solid in it.
//!
//! It knows nothing about players or rules. Those are in `player.rs` and in scripts.

use crate::assets::Library;
use crate::controls::Buttons;
use crate::limp::Limp;
use crate::mesh::Mesh;
use crate::rig::{Face, Figure, Going, Motion, Rig};
use crate::save::{Session, Store, Way, Wish};
use crate::scene::{Material, Object, Scene, Shape};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use rapier3d::parry::utils::Array2;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, FeatureId, HeightFieldFlags, PhysicsWorld, Pose, QueryFilter,
    Ray, RigidBodyBuilder, RigidBodyHandle, SharedShape, Vector,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

/// Physics runs at a fixed rate. Frames in between are blended, so movement stays smooth at any FPS.
pub const STEP: f32 = 1.0 / 120.0;
/// Marks the player's collider, where objects have their id.
pub const PLAYER: u128 = u128::MAX;
/// The same for the land.
pub const LAND: u128 = u128::MAX - 1;
/// Objects that may be woken or put to sleep in one step, so that no step takes long.
const WAKE_AT_ONCE: usize = 500;
const MAX_OBJECTS: usize = 100_000;

pub struct World {
    pub physics: PhysicsWorld,
    /// The game's own copy. The scene in the editor stays as it is.
    pub scene: Scene,
    pub library: Rc<Library>,
    /// In the same order as the objects in the scene.
    pub things: Vec<Thing>,
    index: HashMap<u32, usize>,
    bumps: Bumps,
    next_id: u32,
    doomed: Vec<u32>,
    /// Something looks different from the last picture, apart from things that are moving.
    pub changed: bool,
    /// Something has moved in the last step, so the next frames have to follow it.
    pub moving: bool,
    pub time: f32,
    pub input: Buttons,
    pub texts: BTreeMap<String, Text>,
    pub texts_changed: bool,
    /// Set while a game for Roblox is tried out.
    pub roblox: Option<Box<crate::roblox::run::Panel>>,
    pub sounds: Vec<Sound>,
    /// The last sounds and when they were played, for those who can't listen.
    pub heard: VecDeque<(f32, String)>,
    /// Names of the project's own sound files.
    pub own_sounds: HashSet<String>,
    pub talk: crate::voice::Talk,
    /// A script asked for another scene.
    pub post: crate::cutscene::Post,
    /// The figure of the player is moved by something else than the player: by a cutscene.
    pub acting: bool,
    pub next_scene: Option<(String, Way)>,
    /// Games to save and load once this step is done.
    pub wishes: Vec<Wish>,
    pub session: Session,
    /// Saved games and the settings of the player.
    pub store: Rc<Store>,
    /// Shaking of the gamepad that a script wants: strong, fine, and for how many seconds.
    pub rumble: Option<[f32; 3]>,
    pub discord: crate::discord::Presence,
    /// What is in front of the game: its menus and displays.
    pub menus: crate::menu::run::Menus,
    /// Bright bits that fly for a moment.
    pub sparks: Vec<Spark>,
    /// Things held in front of the camera, by object: where their middle is, measured from it, at the last step and at this one.
    pub held: HashMap<u32, [(Vec3, Quat); 2]>,
    /// Visual effects from the project's files.
    pub show: crate::vfx::show::Show,
    /// The feet of the player, for effects that go along with them.
    pub player_at: (Vec3, Quat),
    /// Where effects shook the ground in this step, and how much.
    pub shakes: Vec<(Vec3, f32)>,
    luck: u32,
    /// The land that the colliders below were made of, one for each tile.
    shaped: Option<crate::land::Land>,
    ground: Vec<Option<ColliderHandle>>,
    /// Around which place things are awake, which object is looked at next, and what has to change.
    focus: Vec3,
    next_look: usize,
    due: Vec<u32>,
    /// Those who find their way by themselves.
    pub nav: crate::nav::Nav,
    /// Where they have got to in this step.
    pub walked: Vec<(u32, (Vec3, Quat))>,
}

#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub old: Vec3,
    pub at: Vec3,
    speed: Vec3,
    pub size: f32,
    pub color: crate::scene::Rgb,
    /// Seconds.
    pub left: f32,
    pub life: f32,
}

const MAX_SPARKS: usize = 1000;

/// The physical side of an object.
#[derive(Default)]
pub struct Thing {
    pub body: Option<RigidBodyHandle>,
    pub collider: Option<ColliderHandle>,
    pub old: (Vec3, Quat),
    pub new: (Vec3, Quat),
    /// It isn't where the scene file puts it any more.
    pub away: bool,
    /// How fast it was after the last step, to notice when something stops it.
    speed: Vec3,
    quiet_until: f32,
    /// Its bones, for models that can move.
    pub mover: Option<Box<Mover>>,
    /// Somebody who has fallen. Physics moves the bones then.
    limp: Option<Box<Limp>>,
}

pub struct Mover {
    pub rig: Arc<Rig>,
    pub motion: Motion,
    /// Metres a second along the ground, smoothed.
    pace: f32,
}

/// A sound to play now, by the name of a built-in one or of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub name: String,
    pub volume: f32,
    /// 1 is as it was made, 2 is an octave higher and twice as fast.
    pub pitch: f32,
    /// Where it comes from. Nothing means everywhere, for buttons and music.
    pub at: Option<Vec3>,
    pub how: How,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Once,
    Loop,
    Stop,
    /// In place of the music before it, over so many seconds. Without a name, the music ends.
    Music(f32),
}

impl Sound {
    pub fn once(name: impl Into<String>, volume: f32, at: Vec3) -> Self {
        Self {
            name: name.into(),
            volume,
            pitch: 1.0,
            at: Some(at),
            how: How::Once,
        }
    }
}

/// What a material sounds like when something touches it.
fn surface(m: Material) -> &'static str {
    use Material::*;
    match m {
        Steel | Iron | Gold => "metal",
        Walnut => "wood",
        Grass => "grass",
        Polymer | Plain | Glowing => "soft",
        Stone | Flagstone | EmberBasalt | Ceramic | Plaster | Cobblestone | Bricks | RoofTiles => {
            "stone"
        }
    }
}

/// Words on the screen. Positions go from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub color: [u8; 3],
}

pub struct Hit {
    /// Nothing means the player or the land.
    pub object: Option<u32>,
    pub position: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    pub land: bool,
}

/// What can be heard all the time in a scene, and how loud.
pub fn ambience(s: &Scene) -> Option<(String, f32)> {
    let e = &s.environment;
    match s.sound.ambience.trim() {
        "none" | "" => None,
        "auto" if e.rain > 0.05 => Some(("rain".into(), 0.35 + 0.65 * e.rain)),
        "auto" if e.snow > 0.05 => Some(("wind".into(), 0.5)),
        "auto" => Some(("air".into(), 0.6)),
        name => Some((name.into(), 1.0)),
    }
}

/// The music of a scene, which goes on in the next one if that has the same.
pub fn music(s: &Scene) -> Sound {
    let name = s.sound.music.trim();
    let name = if name == "none" { "" } else { name };
    Sound {
        name: name.into(),
        volume: s.sound.music_volume,
        pitch: 1.0,
        at: None,
        how: How::Music(1.5),
    }
}

/// The triangles of models in every size they are used in, so that copies share them.
type Bumps = HashMap<(usize, [u32; 3]), SharedShape>;

fn collider(o: &Object, library: &Library, bumps: &mut Bumps) -> Option<ColliderBuilder> {
    let s = o.scale();
    let h = s * 0.5;
    let hull = |shape| {
        let points: Vec<Vector> = Mesh::of(shape)
            .vertices
            .iter()
            .map(|v| Vec3::from(v.pos) * s)
            .collect();
        ColliderBuilder::convex_hull(&points)
            .unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z))
    };
    let round = |a: f32, b: f32| (a - b).abs() < 0.02 * a.max(b);
    Some(match o.shape {
        Shape::None => return None,
        Shape::Box => ColliderBuilder::cuboid(h.x, h.y, h.z),
        Shape::Sphere if round(s.x, s.y) && round(s.y, s.z) => ColliderBuilder::ball(h.x),
        Shape::Cylinder if round(s.x, s.z) => ColliderBuilder::cylinder(h.y, h.x),
        Shape::Model => {
            let number = library.find(o.model.as_deref()?)?;
            let model = &library.models[number].1;
            if model.rig.as_ref().is_some_and(|r| r.has_skin()) {
                // Files show characters with their arms spread out, which nobody should bump into.
                let r = h.x.min(h.z).max(h.y * 0.25).min(h.y);
                if h.z > h.y * 1.2 {
                    ColliderBuilder::cuboid(h.x, h.y, h.z)
                } else {
                    ColliderBuilder::capsule_y(h.y - r, r)
                }
            } else if o.dynamic {
                ColliderBuilder::cuboid(h.x, h.y, h.z)
            } else {
                // Sorting the triangles takes long, so it is done once for each model.
                let plain = model
                    .mesh
                    .bumps
                    .get_or_init(|| {
                        let points = model
                            .mesh
                            .vertices
                            .iter()
                            .map(|v| Vec3::from(v.pos))
                            .collect();
                        let hard = |t: &&[u32]| {
                            !crate::kit::is_leaf(model.mesh.vertices[t[0] as usize].part)
                        };
                        let triangles: Vec<_> = model
                            .mesh
                            .indices
                            .chunks_exact(3)
                            .filter(hard)
                            .map(|t| [t[0], t[1], t[2]])
                            .collect();
                        if triangles.is_empty() {
                            return None;
                        }
                        Some(
                            SharedShape::trimesh(points, triangles)
                                .unwrap_or_else(|_| SharedShape::cuboid(0.5, 0.5, 0.5)),
                        )
                    })
                    .as_ref()?;
                ColliderBuilder::new(
                    bumps
                        .entry((number, s.to_array().map(f32::to_bits)))
                        .or_insert_with(|| {
                            plain.as_trimesh().map_or_else(
                                || SharedShape::cuboid(h.x, h.y, h.z),
                                |t| SharedShape::new(t.clone().scaled(s)),
                            )
                        })
                        .clone(),
                )
            }
        }
        other => hull(other),
    })
}

/// The space in which an object notices others: a little more than its own shape.
/// An object without a shape notices everything in its size, so it works as a zone.
pub fn reach(o: &Object) -> SharedShape {
    let h = o.scale() * 0.5 + Vec3::splat(0.05);
    let round = |a: f32, b: f32| (a - b).abs() < 0.02 * a.max(b);
    match o.shape {
        Shape::Sphere if round(h.x, h.y) && round(h.y, h.z) => SharedShape::ball(h.x),
        Shape::Cylinder if round(h.x, h.z) => SharedShape::cylinder(h.y, h.x),
        _ => SharedShape::cuboid(h.x, h.y, h.z),
    }
}

/// Whether something is too far away to be needed. Large things are needed from further away, small ones only from nearby.
/// What sleeps has to come a little nearer before it wakes, so that nothing flickers at the edge.
fn far_off(o: &Object, at: Vec3, focus: Vec3, reach: f32, asleep: bool) -> bool {
    if reach <= 0.0 {
        return false;
    }
    let size = o.scale().max_element();
    let light = o.light.as_ref().map_or(0.0, |l| l.range);
    let reach = reach * if size < 1.5 && light == 0.0 { 0.5 } else { 1.0 } + size * 4.0 + light;
    at.distance_squared(focus) > (reach * if asleep { 1.0 } else { 1.1 }).powi(2)
}

/// The lowest and highest corner of the physical side of something.
fn space(physics: &PhysicsWorld, t: &Thing) -> Option<(Vec3, Vec3)> {
    let b = physics.colliders.get(t.collider?)?.compute_aabb();
    Some((b.mins, b.maxs))
}

impl Thing {
    #[cfg(test)]
    pub fn rests(&self, w: &World) -> bool {
        self.limp.as_ref().is_none_or(|l| l.rests(&w.physics))
    }
}

impl World {
    pub fn space_of(&self, id: u32) -> Option<(Vec3, Vec3)> {
        space(&self.physics, &self.things[self.at(id)?])
    }

    pub fn new(scene: &Scene, library: Rc<Library>) -> Self {
        let mut physics = PhysicsWorld::new();
        physics.gravity = Vec3::new(0.0, -9.81, 0.0);
        physics.integration_parameters.dt = STEP;
        let mut w = Self {
            physics,
            next_id: scene.next_id(),
            scene: scene.clone(),
            library,
            things: vec![],
            index: HashMap::new(),
            bumps: HashMap::new(),
            doomed: vec![],
            changed: true,
            moving: false,
            time: 0.0,
            input: Buttons::default(),
            texts: BTreeMap::new(),
            texts_changed: false,
            roblox: None,
            sounds: vec![],
            heard: VecDeque::new(),
            own_sounds: HashSet::new(),
            talk: Default::default(),
            post: Default::default(),
            acting: false,
            next_scene: None,
            wishes: vec![],
            session: Session::default(),
            store: Rc::default(),
            rumble: None,
            discord: Default::default(),
            menus: Default::default(),
            sparks: vec![],
            held: HashMap::new(),
            show: Default::default(),
            shakes: vec![],
            player_at: (Vec3::ZERO, Quat::IDENTITY),
            luck: 7,
            shaped: None,
            ground: vec![],
            focus: Vec3::from(scene.spawn),
            next_look: 0,
            due: vec![],
            nav: Default::default(),
            walked: vec![],
        };
        w.shape_land();
        for o in &mut w.scene.objects {
            o.asleep = far_off(o, o.pos(), w.focus, scene.load_distance, false);
        }
        for i in 0..w.scene.objects.len() {
            let thing = w.make(i);
            w.things.push(thing);
            w.index.insert(w.scene.objects[i].id, i);
        }
        w
    }

    fn make(&mut self, i: usize) -> Thing {
        let o = &self.scene.objects[i];
        let at = (o.pos(), o.quat());
        let mut t = Thing {
            old: at,
            new: at,
            ..Default::default()
        };
        t.mover = self
            .library
            .rig(o)
            .filter(|r| !r.clips.is_empty())
            .map(|r| {
                Box::new(Mover {
                    rig: r.clone(),
                    motion: Motion::default(),
                    pace: 0.0,
                })
            });
        // The object that shows the player follows them, and must not block them.
        if o.asleep || !o.solid || self.scene.player.body == Some(o.id) {
            return t;
        }
        // A game that keeps making things of new sizes shouldn't keep them all.
        if self.bumps.len() > 5000 {
            self.bumps.clear();
        }
        let Some(c) = collider(o, &self.library, &mut self.bumps) else {
            return t;
        };
        let c = c.user_data(o.id as u128);
        let pose = Pose::from_parts(at.0, at.1);
        if o.dynamic {
            let c = c.density(350.0).friction(0.7).restitution(0.1);
            let (body, collider) = self.physics.insert(
                RigidBodyBuilder::dynamic().pose(pose).angular_damping(0.4),
                c,
            );
            (t.body, t.collider) = (Some(body), Some(collider));
        } else {
            t.collider = Some(
                self.physics
                    .insert_collider(c.position(pose).friction(0.8), None),
            );
        }
        t
    }

    pub fn at(&self, id: u32) -> Option<usize> {
        self.index.get(&id).copied()
    }
    pub fn object(&self, id: u32) -> Option<&Object> {
        self.at(id).map(|i| &self.scene.objects[i])
    }

    /// Bring the solid side of the land up to date. Only tiles that have changed are made again.
    pub fn shape_land(&mut self) {
        // Asked for in every step, so the usual answer has to be quick.
        match (&self.scene.land, &self.shaped) {
            (None, None) => return,
            (Some(a), Some(b)) if a.same_ground(b) => return,
            _ => {}
        }
        let new = self.scene.land.clone();
        let same = matches!((&new, &self.shaped), (Some(a), Some(b)) if (a.cells, a.step) == (b.cells, b.step));
        if !same {
            for c in std::mem::take(&mut self.ground).into_iter().flatten() {
                self.physics.remove_collider(c);
            }
        }
        if let Some(l) = &new {
            let n = l.across();
            let mut due: Vec<usize> = match &self.shaped {
                // A tile also holds the first points of the next ones.
                Some(old) if same => l
                    .changed(old)
                    .flat_map(|i| {
                        [
                            Some(i),
                            (i % n > 0).then(|| i - 1),
                            i.checked_sub(n),
                            (i % n > 0).then(|| i.checked_sub(n + 1)).flatten(),
                        ]
                    })
                    .flatten()
                    .collect(),
                _ => (0..n * n).collect(),
            };
            due.sort_unstable();
            due.dedup();
            self.ground.resize(n * n, None);
            let (wide, t) = (l.tile_size(), crate::land::TILE);
            for i in due {
                if let Some(c) = self.ground[i].take() {
                    self.physics.remove_collider(c);
                }
                let (x, z) = (i % n, i / n);
                let at = |r: usize, c: usize| l.point((x * t + c) as i64, (z * t + r) as i64);
                let c = ColliderBuilder::heightfield_with_flags(
                    Array2::from_fn(t + 1, t + 1, at),
                    Vec3::new(wide, 1.0, wide),
                    HeightFieldFlags::FIX_INTERNAL_EDGES,
                );
                let middle = l.corner() + Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * wide;
                let pose = Pose::from_parts(Vec3::new(middle.x, 0.0, middle.y), Quat::IDENTITY);
                self.ground[i] = Some(
                    self.physics
                        .insert_collider(c.position(pose).friction(0.9).user_data(LAND), None),
                );
                // Ways over this tile are looked for afresh.
                let (half, tall) = (wide * 0.5, 1e5);
                self.nav.change(Some((
                    Vec3::new(middle.x - half, -tall, middle.y - half),
                    Vec3::new(middle.x + half, tall, middle.y + half),
                )));
            }
        }
        self.shaped = new;
        self.changed = true;
    }

    /// Wake what has come near this place, and put to sleep what is far from it now. Looks at a part of the objects each step.
    pub fn keep_near(&mut self, focus: Vec3) {
        let reach = self.scene.load_distance;
        if reach <= 0.0 {
            return;
        }
        let count = self.scene.objects.len();
        // After a jump to somewhere else there is no time for that.
        let jumped = focus.distance(self.focus) > reach * 0.2;
        self.focus = focus;
        let body = self.scene.player.body;
        let some = if jumped {
            count
        } else {
            (count / 50).clamp(64, 4000).min(count)
        };
        for _ in 0..some {
            self.next_look = if self.next_look + 1 >= count {
                0
            } else {
                self.next_look + 1
            };
            let o = &self.scene.objects[self.next_look];
            if body != Some(o.id)
                && o.asleep != far_off(o, self.things[self.next_look].new.0, focus, reach, o.asleep)
            {
                self.due.push(o.id);
            }
        }
        // All at once after every round, because the picture has to be put together again each time.
        if self.due.is_empty() || !jumped && self.next_look >= some && self.due.len() < WAKE_AT_ONCE
        {
            return;
        }
        let due = if jumped {
            std::mem::take(&mut self.due)
        } else {
            self.due.drain(..self.due.len().min(WAKE_AT_ONCE)).collect()
        };
        for id in due {
            let Some(i) = self.at(id) else { continue };
            let o = &self.scene.objects[i];
            let sleep = far_off(o, self.things[i].new.0, focus, reach, o.asleep);
            // Somebody who has fallen down stays, as their bones lie among what is solid here.
            if sleep != o.asleep && self.things[i].limp.is_none() {
                self.scene.objects[i].asleep = sleep;
                self.remake(id);
                if sleep {
                    self.show
                        .playing
                        .retain(|p| !p.of_object || p.start.on != Some(id) || !p.effect.endless);
                } else if self.scene.objects[i]
                    .effect
                    .as_deref()
                    .and_then(|n| self.show.store.find(n).ok())
                    .is_some_and(|e| e.endless)
                {
                    let _ = self.show_effect(id, true);
                }
            }
        }
    }

    /// How many objects are here now, and how many there are.
    pub fn awake(&self) -> (usize, usize) {
        (
            self.scene.objects.iter().filter(|o| !o.asleep).count(),
            self.scene.objects.len(),
        )
    }

    /// Put a new object into the running game.
    pub fn spawn(&mut self, mut o: Object) -> Result<u32, String> {
        if self.things.len() >= MAX_OBJECTS {
            return Err(format!("there are already {MAX_OBJECTS} objects"));
        }
        crate::scene::check_object(&o)?;
        o.id = self.next_id;
        self.put(o)
    }

    /// Put an object in under the number it has already.
    pub fn put(&mut self, o: Object) -> Result<u32, String> {
        if self.at(o.id).is_some() {
            return Err(format!("there is already an object with the id {}", o.id));
        }
        self.next_id = self.next_id.max(o.id.saturating_add(1));
        let (id, i) = (o.id, self.things.len());
        self.scene.objects.push(o);
        self.index.insert(id, i);
        let thing = self.make(i);
        self.things.push(thing);
        self.changed = true;
        self.nav.change(self.space_of(id));
        if self.scene.objects[i].effect.is_some() {
            self.show_effect(id, false)?;
        }
        Ok(id)
    }

    /// Where an object is, for what goes along with it.
    fn place_of(things: &[Thing], index: &HashMap<u32, usize>, id: u32) -> Option<(Vec3, Quat)> {
        things.get(*index.get(&id)?).map(|t| t.new)
    }
    fn place_for(&self, id: u32) -> Option<(Vec3, Quat)> {
        if id == crate::vfx::show::PLAYER {
            Some(self.player_at)
        } else {
            Self::place_of(&self.things, &self.index, id)
        }
    }

    /// Play what the object's `effect` says.
    pub fn show_effect(&mut self, id: u32, already: bool) -> Result<(), String> {
        let Some(i) = self.at(id) else { return Ok(()) };
        // Too far away: it begins when somebody comes near.
        if self.scene.objects[i].asleep {
            return self.scene.objects[i]
                .effect
                .as_deref()
                .filter(|n| !n.is_empty())
                .map_or(Ok(()), |n| self.show.store.find(n).map(|_| ()));
        }
        let at = self.things[i].new;
        let e = self
            .show
            .of_object(&self.scene.objects[i], |_| Some(at), already)?;
        if let Some(e) = e.filter(|_| !already) {
            self.hear_effect(&e, self.things[i].new.0, 1.0);
        }
        Ok(())
    }

    /// The effects of all objects, as the game begins. Gives back what is wrong.
    pub fn show_effects(&mut self) -> Vec<String> {
        let ids: Vec<u32> = self
            .scene
            .objects
            .iter()
            .filter(|o| o.effect.is_some())
            .map(|o| o.id)
            .collect();
        ids.into_iter()
            .filter_map(|id| self.show_effect(id, true).err())
            .collect()
    }

    /// The effects of all objects as they are some time into a game: those that go on do, and the others are over.
    pub fn effects_go_on(&mut self) {
        self.show.playing.retain(|p| !p.of_object);
        let _ = self.show_effects();
        let time = self.time;
        self.show
            .playing
            .retain(|p| !p.of_object || p.effect.endless || time < p.effect.whole());
    }

    /// Start an effect for a script.
    pub fn effect(&mut self, name: &str, start: crate::vfx::show::Start) -> Result<u32, String> {
        let quiet = start.quiet;
        let size = start.size;
        let mut show = std::mem::take(&mut self.show);
        let started = show.start(name, start, |id| self.place_for(id));
        self.show = show;
        let (id, e) = started?;
        if !quiet {
            let at = self
                .show
                .playing
                .last()
                .map_or(Vec3::ZERO, |p| p.position());
            self.hear_effect(&e, at, size);
        }
        Ok(id)
    }

    fn hear_effect(&mut self, e: &crate::vfx::Effect, at: Vec3, size: f32) {
        if !e.sound.is_empty() {
            // Large ones sound deeper.
            let pitch = size.max(0.05).powf(-0.25).clamp(0.6, 1.6);
            self.play(Sound {
                pitch,
                ..Sound::once(e.sound.clone(), e.sound_volume, at)
            });
        }
        if e.shake > 0.0 {
            self.shakes.push((at, e.shake * size.clamp(0.2, 3.0)));
        }
    }

    fn step_effects(&mut self) {
        if self.show.playing.is_empty() {
            return;
        }
        let mut show = std::mem::take(&mut self.show);
        show.step(
            STEP,
            |id| self.place_for(id),
            |from, skip| {
                let hit = self.ray(from + Vec3::Y * 0.1, Vec3::NEG_Y, 200.0, |who| {
                    who == PLAYER || skip.is_some_and(|s| who == s as u128)
                });
                hit.map_or(from.y - 200.0, |h| h.position.y)
            },
        );
        self.show = show;
    }

    /// A number that no object has or will get.
    pub fn free_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// The object stays until the end of the step, so that scripts can finish with it.
    pub fn destroy(&mut self, id: u32) {
        if !self.doomed.contains(&id) {
            self.doomed.push(id);
        }
    }
    /// Everything that is still to be made or moved counts from this moment on.
    pub fn set_time(&mut self, time: f32) {
        self.time = time;
        self.things
            .iter_mut()
            .for_each(|t| t.quiet_until = time + 0.4);
    }
    pub fn is_doomed(&self, id: u32) -> bool {
        self.doomed.contains(&id)
    }

    /// Really remove what was destroyed. Returns the ids.
    pub fn bury(&mut self) -> Vec<u32> {
        if self.doomed.is_empty() {
            return vec![];
        }
        let doomed = std::mem::take(&mut self.doomed);
        for id in &doomed {
            self.held.remove(id);
            let space = self.space_of(*id);
            self.nav.change(space);
            self.nav.gone(*id);
            let Some(i) = self.index.remove(id) else {
                continue;
            };
            self.show.leave(*id);
            let t = self.things.swap_remove(i);
            self.scene.objects.swap_remove(i);
            if let Some(o) = self.scene.objects.get(i) {
                self.index.insert(o.id, i);
            }
            match (t.body, t.collider) {
                (Some(b), _) => drop(self.physics.remove_body(b)),
                (None, Some(c)) => drop(self.physics.remove_collider(c)),
                _ => {}
            }
            if let Some(l) = t.limp {
                l.remove(&mut self.physics);
            }
        }
        self.changed = true;
        doomed
    }

    /// Build the physical side again after a change of size or solidity.
    pub fn remake(&mut self, id: u32) {
        let Some(i) = self.at(id) else { return };
        self.nav.change(self.space_of(id));
        let old = std::mem::take(&mut self.things[i]);
        match (old.body, old.collider) {
            (Some(b), _) => drop(self.physics.remove_body(b)),
            (None, Some(c)) => drop(self.physics.remove_collider(c)),
            _ => {}
        }
        let mut new = self.make(i);
        (new.old, new.new, new.away) = (old.old, old.new, old.away);
        if let (Some(a), Some(b)) = (&mut new.mover, old.mover)
            && Arc::ptr_eq(&a.rig, &b.rig)
        {
            *a = b;
        }
        if let Some(l) = old.limp {
            // Somebody who lies there goes on lying there.
            for (b, c) in [(new.body.take(), new.collider.take())] {
                match (b, c) {
                    (Some(b), _) => drop(self.physics.remove_body(b)),
                    (None, Some(c)) => drop(self.physics.remove_collider(c)),
                    _ => {}
                }
            }
            new.limp = Some(l);
        }
        self.things[i] = new;
        self.nav.change(self.space_of(id));
        self.set_pose(id, old.new.0, old.new.1, false);
        self.changed = true;
    }

    /// Move something. With `jump` it appears there at once, without a blend from the old place.
    pub fn set_pose(&mut self, id: u32, pos: Vec3, rot: Quat, jump: bool) {
        let Some(i) = self.at(id) else { return };
        if self.things[i].limp.is_some() {
            // Who has fallen lies where they fell, until somebody puts them somewhere else.
            if !jump {
                return;
            }
            self.stand_up(i);
        }
        if self.things[i].new != (pos, rot) {
            self.nav
                .stir(id, self.time, || space(&self.physics, &self.things[i]));
        }
        let t = &mut self.things[i];
        t.new = (pos, rot);
        t.away = true;
        if jump {
            t.old = t.new;
            self.changed = true;
        }
        self.moving = true;
        let pose = Pose::from_parts(pos, rot);
        if let Some(b) = t.body.and_then(|b| self.physics.bodies.get_mut(b)) {
            b.set_position(pose, true);
        } else if let Some(c) = t.collider.and_then(|c| self.physics.colliders.get_mut(c)) {
            c.set_position(pose);
        }
        self.nav
            .follow(id, || space(&self.physics, &self.things[i]));
        let o = &mut self.scene.objects[i];
        o.position = pos.to_array();
        let (y, x, z) = rot.to_euler(EulerRot::YXZ);
        o.rotation = [x, y, z].map(f32::to_degrees);
    }

    /// Let a character fall, as physics has it. `push` is how fast they are thrown, in metres a second.
    pub fn fall(&mut self, id: u32, push: Vec3) -> Result<(), String> {
        let i = self.at(id).ok_or("there is no such object")?;
        let (t, o) = (&mut self.things[i], &self.scene.objects[i]);
        if let Some(l) = &mut t.limp {
            l.push(&mut self.physics, push);
            return Ok(());
        }
        let none = || {
            format!(
                "'{}' can't fall: only 3D characters with arms and legs can, and their bones need names that say what they are",
                o.name
            )
        };
        let m = t.mover.as_deref_mut().ok_or_else(none)?;
        let way = |p: (Vec3, Quat)| {
            Mat4::from_scale_rotation_translation(
                Vec3::splat(o.scale().y / m.rig.height.max(0.01)),
                p.1,
                p.0,
            )
        };
        let (before, now) = (
            m.motion.standing(&m.rig, 0.0),
            m.motion.standing(&m.rig, 1.0),
        );
        let limp = Limp::new(
            &mut self.physics,
            &m.rig,
            (&before, way(t.old)),
            (&now, way(t.new)),
            push,
            id,
        )
        .ok_or_else(none)?;
        m.motion.lie(now);
        // Where they stood there is room again.
        let stood = space(&self.physics, t);
        self.nav.change(stood);
        t.limp = Some(Box::new(limp));
        t.away = true;
        match (t.body.take(), t.collider.take()) {
            (Some(b), _) => drop(self.physics.remove_body(b)),
            (None, Some(c)) => drop(self.physics.remove_collider(c)),
            _ => {}
        }
        Ok(())
    }
    pub fn has_fallen(&self, id: u32) -> bool {
        self.at(id).is_some_and(|i| self.things[i].limp.is_some())
    }
    /// Give the bones back to the animations, and the solid shape to the object.
    fn stand_up(&mut self, i: usize) {
        let Some(l) = self.things[i].limp.take() else {
            return;
        };
        l.remove(&mut self.physics);
        let old = std::mem::take(&mut self.things[i]);
        let mut new = self.make(i);
        (new.old, new.new, new.away, new.mover) = (old.old, old.new, true, old.mover);
        if let Some(m) = &mut new.mover {
            let pose = m.motion.standing(&m.rig, 1.0);
            m.motion.rise(&m.rig, pose);
        }
        self.things[i] = new;
    }
    /// Get up where they lie. Returns how many seconds it takes.
    pub fn get_up(&mut self, id: u32) -> Option<f32> {
        let i = self.at(id)?;
        let l = self.things[i].limp.as_ref()?;
        let rig = self.things[i].mover.as_ref()?.rig.clone();
        let (hips, _) = l.hips(&self.physics);
        let tall = self.scene.objects[i].size[1];
        let ground = self
            .ray(hips + Vec3::Y * 0.3 * tall, Vec3::NEG_Y, tall * 1.5, |d| {
                d == id as u128 || d == PLAYER
            })
            .map_or(hips.y, |h| h.position.y);
        let (at, turn) = (
            hips.with_y(ground + tall * 0.5),
            Quat::from_rotation_y(l.ahead(&self.physics, &rig)),
        );
        let pose = l.pose(&self.physics, &rig, at, turn);
        self.stand_up(i);
        let takes = self.things[i]
            .mover
            .as_mut()
            .map(|m| m.motion.rise(&rig, pose));
        self.set_pose(id, at, turn, true);
        takes
    }

    /// The same object with other settings. It stays where it is.
    pub fn replace(&mut self, id: u32, new: Object) {
        let Some(i) = self.at(id) else { return };
        let old = &self.scene.objects[i];
        let physical = |o: &Object| (o.shape, o.model.clone(), o.size, o.solid, o.dynamic);
        let other = physical(old) != physical(&new);
        self.scene.objects[i] = Object {
            position: old.position,
            rotation: old.rotation,
            ..new
        };
        self.changed = true;
        if other {
            self.remake(id);
        }
    }

    /// Place, speed and face as they were saved.
    pub fn put_back(&mut self, id: u32, s: &crate::save::ThingState) {
        if let Some((pos, rot)) = s.pose {
            let (pos, rot) = (Vec3::from(pos), Quat::from_array(rot));
            if pos.is_finite() && rot.is_finite() && rot.length_squared() > 0.01 {
                self.set_pose(id, pos, rot.normalize(), true);
            }
        }
        let Some(i) = self.at(id) else { return };
        let t = &mut self.things[i];
        if let (Some((v, turn)), Some(b)) =
            (s.speed, t.body.and_then(|b| self.physics.bodies.get_mut(b)))
        {
            let (v, turn) = (Vec3::from(v), Vec3::from(turn));
            if v.is_finite() && turn.is_finite() {
                b.set_linvel(v, true);
                b.set_angvel(turn, true);
                t.speed = v;
            }
        }
        if let Some(m) = &mut t.mover {
            m.motion.face = s.face;
        }
        if s.fallen && !self.has_fallen(id) {
            // Where they lay was the middle of the body, and they fall from standing there.
            let (at, turn) = self.things[i].new;
            let tall = self.scene.objects[i].size[1];
            let ground = self
                .ray(at + Vec3::Y * 0.3 * tall, Vec3::NEG_Y, tall * 1.5, |d| {
                    d == id as u128 || d == PLAYER
                })
                .map_or(at.y, |h| h.position.y);
            let ahead = (turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
            self.set_pose(
                id,
                at.with_y(ground + tall * 0.5),
                Quat::from_rotation_y(ahead.x.atan2(ahead.z)),
                true,
            );
            let _ = self.fall(id, Vec3::ZERO);
        }
    }

    /// Before anything moves in this step.
    pub fn begin_step(&mut self) {
        self.time += STEP;
        self.moving = false;
        for t in self.things.iter_mut().filter(|t| t.away) {
            t.old = t.new;
        }
        for h in self.held.values_mut() {
            h[0] = h[1];
        }
    }

    /// Throw some sparks from a place in all directions.
    pub fn burst(
        &mut self,
        at: Vec3,
        count: usize,
        speed: f32,
        size: f32,
        color: crate::scene::Rgb,
    ) {
        let mut chance = || {
            self.luck = self
                .luck
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            (self.luck >> 8) as f32 / (1u32 << 24) as f32
        };
        for _ in 0..count.min(MAX_SPARKS.saturating_sub(self.sparks.len())) {
            let (turn, up) = (chance() * std::f32::consts::TAU, chance() * 1.6 - 0.6);
            let way = Vec3::new(turn.sin(), up, turn.cos()).normalize_or(Vec3::Y);
            let life = 0.35 + chance() * 0.5;
            let fast = speed * (0.4 + 0.6 * chance());
            self.sparks.push(Spark {
                old: at,
                at,
                speed: way * fast + Vec3::Y * speed * 0.4,
                size: size * (0.6 + 0.8 * chance()),
                color,
                left: life,
                life,
            });
        }
    }

    fn fly(&mut self) {
        if self.sparks.is_empty() {
            return;
        }
        // Also when the last one goes, so that it disappears from the picture.
        self.moving = true;
        self.sparks.retain_mut(|s| {
            s.old = s.at;
            s.speed += Vec3::NEG_Y * 9.0 * STEP;
            s.speed *= 1.0 - 1.5 * STEP;
            s.at += s.speed * STEP;
            s.left -= STEP;
            s.left > 0.0
        });
    }

    /// Let physics move everything that is loose.
    pub fn physics_step(&mut self) {
        self.fly();
        self.physics.step();
        let (now, listen) = (self.time, self.scene.sound.impacts && self.time > 0.4);
        let mut bumps = vec![];
        for (t, o) in self.things.iter_mut().zip(&mut self.scene.objects) {
            if let (Some(l), Some(m)) = (&mut t.limp, t.mover.as_deref_mut()) {
                l.calm(&mut self.physics);
                let (hips, speed) = l.hips(&self.physics);
                let bump = (speed - t.speed - self.physics.gravity * STEP).length();
                t.speed = speed;
                if listen && bump > 0.9 && now > t.quiet_until {
                    t.quiet_until = now + 0.25;
                    bumps.push((o.id, bump, hips));
                }
                let rests = l.rests(&self.physics) && t.new.0 == t.old.0;
                t.new = (hips, l.turn);
                o.position = hips.to_array();
                m.motion.lie(l.pose(&self.physics, &m.rig, hips, l.turn));
                self.moving |= !rests;
                continue;
            }
            let Some(b) = t.body.and_then(|b| self.physics.bodies.get(b)) else {
                continue;
            };
            if b.is_sleeping() {
                t.speed = Vec3::ZERO;
                continue;
            }
            let speed = b.linvel();
            let bump = (speed - t.speed - self.physics.gravity * STEP).length();
            t.speed = speed;
            if listen && bump > 0.9 && now > t.quiet_until {
                t.quiet_until = now + 0.09;
                bumps.push((o.id, bump, t.old.0));
            }
            t.new = (b.translation(), *b.rotation());
            t.away = true;
            o.position = t.new.0.to_array();
            let moves = t.new.0.distance_squared(t.old.0) > 1e-10
                || t.new.1.dot(t.old.1).abs() < 0.999_999_9;
            self.moving |= moves;
            if moves {
                self.nav.stir(o.id, now, || space(&self.physics, t));
            }
        }
        self.nav.settle(now);
        for (id, bump, at) in bumps {
            let Some(o) = self.object(id) else { continue };
            // Big things sound deeper.
            let pitch = (0.6 / o.scale().max_element()).powf(0.35).clamp(0.55, 1.7);
            let name = if self.has_fallen(id) {
                "hit/soft".into()
            } else {
                format!("hit/{}", self.sounds_like(o, None))
            };
            self.play(Sound {
                pitch,
                ..Sound::once(name, (bump / 7.0).clamp(0.08, 1.0), at)
            });
        }
        self.step_effects();
    }

    /// Let everything with bones go on. `player` is how fast the player goes, and whether they stand on something.
    /// `stand` is where the figure of the player is, and `eye` about where somebody looks from.
    pub fn animate(&mut self, player: (Vec3, bool), stand: (Vec3, Quat), eye: Vec3) {
        let (body, feet) = (
            self.scene.player.body.filter(|_| !self.acting),
            self.scene.feet,
        );
        let physics = &self.physics;
        for (t, o) in self.things.iter_mut().zip(&self.scene.objects) {
            let Some(m) = t.mover.as_deref_mut().filter(|_| o.visible && !o.asleep) else {
                continue;
            };
            let by = if body == Some(o.id) {
                player.0
            } else {
                (t.new.0 - t.old.0) / STEP
            };
            let speed = Vec3::new(by.x, 0.0, by.z).length();
            m.pace += (speed - m.pace) * 0.12;
            let air = (body == Some(o.id) && !player.1).then_some(by.y);
            let going = Going {
                speed: m.pace,
                air,
                scale: o.scale().y / m.rig.height.max(0.01),
                at: t.new.0,
                turn: t.new.1,
                seed: o.id,
            };
            let going = if Some(o.id) == body && t.limp.is_none() {
                Going {
                    at: stand.0,
                    turn: stand.1,
                    ..going
                }
            } else {
                going
            };
            let id = o.id as u128;
            let below = |from: Vec3, far: f32| {
                let test = |_: ColliderHandle, c: &rapier3d::prelude::Collider| {
                    c.user_data != id && c.user_data != PLAYER
                };
                let (_, hit) = physics.cast_ray_and_get_normal(
                    &Ray::new(from, Vec3::NEG_Y),
                    far,
                    true,
                    QueryFilter::default().predicate(&test),
                )?;
                Some((hit.time_of_impact, hit.normal))
            };
            self.moving |= m.motion.step_on(
                &m.rig,
                o.animation.as_deref(),
                going,
                feet.then_some((eye, &below)),
            );
        }
    }

    /// Where the bones of everything visible are. `t` goes from the last step (0) to this one (1).
    pub fn figures(&self, t: f32) -> HashMap<u32, (Figure, Face)> {
        let all = self
            .things
            .iter()
            .zip(&self.scene.objects)
            .filter(|(_, o)| o.visible && !o.asleep);
        all.filter_map(|(a, o)| Some((o.id, a.mover.as_ref()?)))
            .map(|(id, m)| {
                (
                    id,
                    (
                        m.rig.figure(&m.motion.pose(&m.rig, t)),
                        Face {
                            shown: m.motion.shown_face(&m.rig.moods),
                            wanted: m.motion.face,
                        },
                    ),
                )
            })
            .collect()
    }

    pub fn play(&mut self, sound: Sound) {
        if self.sounds.len() < 200 {
            if self.heard.len() >= 24 {
                self.heard.pop_front();
            }
            if sound.how != How::Stop && !sound.name.is_empty() {
                self.heard.push_back((self.time, sound.name.clone()));
            }
            self.sounds.push(sound);
        }
    }

    /// What an object sounds like. Models can be made of several things, so a triangle can be named.
    fn sounds_like(&self, o: &Object, triangle: Option<u32>) -> &'static str {
        if o.shape != Shape::Model {
            return if o.surface.is_some() {
                "stone"
            } else {
                surface(o.material)
            };
        }
        let model = o
            .model
            .as_deref()
            .and_then(|m| self.library.find(m))
            .map(|i| &self.library.models[i].1);
        let Some(mesh) = model.map(|m| &m.mesh) else {
            return "stone";
        };
        let hard = |t: &&[u32]| !crate::kit::is_leaf(mesh.vertices[t[0] as usize].part);
        let mut triangles = mesh.indices.chunks_exact(3).filter(hard);
        let Some(t) = triangles.nth(triangle.unwrap_or(0) as usize) else {
            return "stone";
        };
        let part = mesh.vertices[t[0] as usize].part;
        if part == 0 {
            surface(o.material)
        } else {
            Material::ALL
                .get((part >> 24) as usize & 15)
                .map_or("stone", |m| surface(*m))
        }
    }

    /// What someone at this place stands on.
    pub fn ground(&self, from: Vec3, far: f32) -> &'static str {
        let test = |_: ColliderHandle, c: &rapier3d::prelude::Collider| c.user_data != PLAYER;
        let filter = QueryFilter::default().predicate(&test);
        let Some((c, hit)) =
            self.physics
                .cast_ray_and_get_normal(&Ray::new(from, Vec3::NEG_Y), far, true, filter)
        else {
            return "stone";
        };
        let snow = self.scene.environment.snow > 0.3;
        if snow && self.ray(from, Vec3::Y, 60.0, |d| d == PLAYER).is_none() {
            return "snow";
        }
        let data = self.physics.colliders.get(c).map(|c| c.user_data);
        if let (Some(LAND), Some(l)) = (data, &self.scene.land) {
            let layer = &l.layers[l.layer_at(Vec2::new(from.x, from.z))];
            // Earth and sand are made of the same material as walls, but sound like the ground.
            return if layer.name == "snow" {
                "snow"
            } else if matches!(layer.name.as_str(), "earth" | "sand") {
                "grass"
            } else {
                surface(layer.material)
            };
        }
        let id = data.and_then(|d| u32::try_from(d).ok());
        let triangle = match hit.feature {
            // The backs of triangles are counted after all the fronts.
            FeatureId::Face(i) => Some(i),
            _ => None,
        };
        id.and_then(|id| self.object(id))
            .map_or("stone", |o| self.sounds_like(o, triangle))
    }

    /// Places of everything that isn't where the scene has it. `t` goes from the last step (0) to this one (1).
    pub fn poses(&self, t: f32) -> HashMap<u32, (Vec3, Quat)> {
        self.things
            .iter()
            .zip(&self.scene.objects)
            .filter(|(t, _)| t.away)
            .map(|(a, o)| (o.id, (a.old.0.lerp(a.new.0, t), a.old.1.slerp(a.new.1, t))))
            .collect()
    }

    pub fn ray(&self, from: Vec3, dir: Vec3, far: f32, skip: impl Fn(u128) -> bool) -> Option<Hit> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO || !from.is_finite() || !far.is_finite() {
            return None;
        }
        let test = |_: ColliderHandle, c: &rapier3d::prelude::Collider| !skip(c.user_data);
        let filter = QueryFilter::default().predicate(&test);
        let (c, hit) =
            self.physics
                .cast_ray_and_get_normal(&Ray::new(from, dir), far, true, filter)?;
        let data = self.physics.colliders.get(c)?.user_data;
        let far = hit.time_of_impact;
        Some(Hit {
            object: u32::try_from(data).ok(),
            position: from + dir * far,
            normal: hit.normal,
            distance: far,
            land: data == LAND,
        })
    }

    /// Everything that overlaps a shape: objects by id, and the player.
    pub fn overlaps(&self, shape: &SharedShape, at: (Vec3, Quat), skip: u32) -> Vec<u128> {
        let filter = QueryFilter::default();
        let hits = self
            .physics
            .intersect_shape(Pose::from_parts(at.0, at.1), &**shape, filter);
        hits.map(|(_, c)| c.user_data)
            .filter(|d| *d != skip as u128 && *d != LAND)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Model;
    use crate::mesh::Mesh;

    #[test]
    fn copies_share_their_shape_and_sizes_stay_right() {
        let mut library = Library::default();
        library.models.push((
            "block".into(),
            Model {
                mesh: Mesh::of(Shape::Box),
                size: Vec3::ONE,
                parts: vec![],
                surfaces: vec![],
                centre: Vec3::ZERO,
                lamps: vec![],
                rig: None,
                drawing: None,
            },
        ));
        let block = |id, x: f32, size: [f32; 3]| Object {
            id,
            shape: Shape::Model,
            model: Some("block".into()),
            position: [x, 0.0, 0.0],
            size,
            ..Default::default()
        };
        let objects = vec![
            block(1, 0.0, [1.0, 2.0, 1.0]),
            block(2, 10.0, [1.0, 2.0, 1.0]),
            block(3, 20.0, [1.0, 6.0, 1.0]),
        ];
        let mut w = World::new(
            &Scene {
                objects,
                ..Default::default()
            },
            Rc::new(library),
        );
        // Rays find things after the first step.
        w.physics.step();
        assert_eq!(w.bumps.len(), 2);
        for (x, top) in [(0.0, 1.0), (10.0, 1.0), (20.0, 3.0)] {
            let hit = w.physics.cast_ray_and_get_normal(
                &Ray::new(Vec3::new(x + 0.2, 50.0, 0.1), Vec3::NEG_Y),
                100.0,
                true,
                QueryFilter::default(),
            );
            let far = hit.unwrap().1.time_of_impact;
            assert!((50.0 - far - top).abs() < 1e-3, "{x}: {far}");
        }
    }

    fn hilly() -> Scene {
        let mut s = Scene::default();
        crate::land::apply(&mut s, &serde_json::json!({ "do": "make", "shape": "hills", "size": 256, "step": 1, "height": 30, "width": 80 })).unwrap();
        s
    }

    #[test]
    fn the_land_is_solid_just_where_it_is_drawn() {
        let mut w = World::new(&hilly(), Rc::default());
        w.physics.step();
        let check = |w: &World| {
            let l = w.scene.land.as_ref().unwrap();
            for i in 0..300 {
                let at = Vec2::new(
                    (i * 37 % 250) as f32 - 124.63,
                    (i * 91 % 251) as f32 - 124.21,
                );
                let hit = w
                    .ray(Vec3::new(at.x, 100.0, at.y), Vec3::NEG_Y, 200.0, |_| false)
                    .unwrap();
                assert!(
                    hit.land
                        && hit.object.is_none()
                        && (hit.position.y - l.height(at)).abs() < 0.01,
                    "{at}: {} and {}",
                    hit.position.y,
                    l.height(at)
                );
            }
        };
        check(&w);
        // Also on the seams, after only some tiles were made again.
        let before = w.ground.clone();
        w.scene.land.as_mut().unwrap().touch(
            Vec2::new(1.0, 3.0),
            &crate::land::Brush {
                amount: 9.0,
                ..Default::default()
            },
        );
        w.shape_land();
        w.physics.step();
        check(&w);
        assert!(
            w.ground.iter().zip(&before).any(|(a, b)| a == b) && w.physics.colliders.len() == 16
        );
    }

    #[test]
    fn far_things_sleep_until_somebody_comes() {
        let mut s = hilly();
        s.load_distance = 50.0;
        for i in 0..100 {
            s.add(Object {
                position: [i as f32 * 10.0, 50.0, 0.0],
                size: [2.0; 3],
                effect: Some("campfire".into()),
                ..Default::default()
            });
        }
        let mut w = World::new(&s, Rc::default());
        assert!(w.show_effects().is_empty());
        let (near, all) = w.awake();
        assert!((5..=8).contains(&near) && all == 100, "{near}");
        let solid = w.physics.colliders.len();
        // Walking there, and then a jump to the other end.
        for i in 0..1200 {
            w.keep_near(Vec3::new(i as f32 * 0.25, 50.0, 0.0));
        }
        assert!(
            !w.scene.objects[30].asleep
                && w.scene.objects[0].asleep
                && w.physics.colliders.len() > solid
        );
        w.keep_near(Vec3::new(990.0, 50.0, 0.0));
        assert!(!w.scene.objects[99].asleep && w.scene.objects[30].asleep && w.awake().0 <= 8);
        // Only what is near burns.
        assert_eq!(w.show.playing.len(), w.awake().0);
        // Nobody notices with everything near.
        s.load_distance = 0.0;
        assert_eq!(World::new(&s, Rc::default()).awake(), (100, 100));
    }
}

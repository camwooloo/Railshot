//! The effects of a running game: which ones play, where they are and what they follow. Also those of a scene that is being edited.

use super::draw::{Item, PATH};
use super::{Effect, Store};
use crate::scene::{Object, Rgb, Scene, Shape};
use glam::{Quat, Vec3, Vec4};
use std::collections::VecDeque;
use std::sync::Arc;

/// So many may play at once. When there are more, the oldest that would end by itself has to go.
pub const MOST: usize = 400;

/// Stands for the player where the id of an object is wanted.
pub const PLAYER: u32 = u32::MAX;

/// What a script can ask for when it starts one.
#[derive(Clone, Debug)]
pub struct Start {
    pub at: Vec3,
    pub rot: Quat,
    pub size: f32,
    pub tint: Vec3,
    pub goal: Option<Goal>,
    pub speed: f32,
    /// Go along with this object.
    pub on: Option<u32>,
    pub quiet: bool,
}

impl Default for Start {
    fn default() -> Self {
        Self {
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            size: 1.0,
            tint: Vec3::ONE,
            goal: None,
            speed: 1.0,
            on: None,
            quiet: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Place(Vec3),
    Object(u32),
}

#[derive(Clone, Debug)]
pub struct Playing {
    pub id: u32,
    pub effect: Arc<Effect>,
    pub start: Start,
    /// On an object, `start.at` and `start.rot` are measured from it.
    old: (Vec3, Quat),
    now: (Vec3, Quat),
    old_goal: Option<Vec3>,
    goal: Option<Vec3>,
    pub age: f64,
    pub stopped: f64,
    /// It belongs to the `effect` of its object, and not to a script.
    pub of_object: bool,
    path: VecDeque<Vec4>,
    floor: f32,
    /// Where the ground was last looked for.
    looked: Option<Vec3>,
}

impl Playing {
    pub fn position(&self) -> Vec3 {
        self.now.0
    }
    /// Put it there at once, without a trail from the old place.
    pub fn jump(&mut self, at: Vec3) {
        (self.start.on, self.start.at) = (None, at);
        (self.old.0, self.now.0) = (at, at);
        self.path.clear();
    }
    /// Seconds between two places on its way.
    fn gap(&self) -> f64 {
        (self.effect.longest() as f64 / (PATH - 2) as f64).max(1.0 / 60.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Show {
    pub store: Store,
    pub playing: Vec<Playing>,
    next: u32,
}

impl Show {
    /// Begin one. `place` says where an object is.
    pub fn start(
        &mut self,
        name: &str,
        start: Start,
        place: impl Fn(u32) -> Option<(Vec3, Quat)>,
    ) -> Result<(u32, Arc<Effect>), String> {
        let effect = self.store.find(name)?;
        if self.playing.len() >= MOST {
            let oldest = self
                .playing
                .iter()
                .position(|p| !p.effect.endless)
                .unwrap_or(0);
            self.playing.remove(oldest);
        }
        self.next += 1;
        let mut p = Playing {
            id: self.next,
            effect: effect.clone(),
            old: (start.at, start.rot),
            now: (start.at, start.rot),
            old_goal: None,
            goal: None,
            start,
            age: 0.0,
            stopped: f64::INFINITY,
            of_object: false,
            path: VecDeque::new(),
            floor: -1.0e4,
            looked: None,
        };
        locate(&mut p, &place);
        (p.old, p.old_goal) = (p.now, p.goal);
        self.playing.push(p);
        Ok((self.next, effect))
    }

    /// What an object's own `effect` says. An endless one looks as if it had been there for a while.
    pub fn of_object(
        &mut self,
        o: &Object,
        place: impl Fn(u32) -> Option<(Vec3, Quat)>,
        already: bool,
    ) -> Result<Option<Arc<Effect>>, String> {
        self.forget(o.id);
        let Some(name) = o.effect.as_deref().filter(|n| !n.is_empty()) else {
            return Ok(None);
        };
        let start = Start {
            at: Vec3::Y * o.effect_up,
            size: o.effect_size,
            on: Some(o.id),
            tint: tint(o),
            ..Default::default()
        };
        let (_, e) = self.start(name, start, place)?;
        if let Some(p) = self.playing.last_mut() {
            p.of_object = true;
            if already && e.endless {
                p.age = e.longest() as f64 + 1.0;
            }
        }
        Ok(Some(e))
    }

    /// The effect of an object ends, because it got another one or is gone.
    pub fn forget(&mut self, object: u32) {
        for p in self
            .playing
            .iter_mut()
            .filter(|p| p.of_object && p.start.on == Some(object))
        {
            p.of_object = false;
            p.stopped = p.stopped.min(p.age);
        }
    }

    /// An object is gone. What it had burns out where it was.
    pub fn leave(&mut self, object: u32) {
        for p in self.playing.iter_mut() {
            if p.start.goal == Some(Goal::Object(object)) {
                p.start.goal = p.goal.map(Goal::Place);
            }
            if p.start.on == Some(object) {
                (p.start.on, p.start.at, p.start.rot, p.of_object) =
                    (None, p.now.0, p.now.1, false);
                if p.effect.endless {
                    p.stopped = p.stopped.min(p.age);
                }
            }
        }
    }

    pub fn get(&mut self, id: u32) -> Option<&mut Playing> {
        self.playing.iter_mut().find(|p| p.id == id)
    }
    pub fn stop(&mut self, id: u32) {
        if let Some(p) = self.get(id) {
            p.stopped = p.stopped.min(p.age);
        }
    }

    /// One step of the game. `ground` finds the height of the floor below a place.
    pub fn step(
        &mut self,
        dt: f32,
        place: impl Fn(u32) -> Option<(Vec3, Quat)>,
        ground: impl Fn(Vec3, Option<u32>) -> f32,
    ) {
        for p in &mut self.playing {
            p.age += (dt * p.start.speed) as f64;
            (p.old, p.old_goal) = (p.now, p.goal);
            locate(p, &place);
            if p.effect.needs_floor() && p.looked.is_none_or(|l| l.distance_squared(p.now.0) > 0.25)
            {
                p.looked = Some(p.now.0);
                p.floor = ground(p.now.0, p.start.on);
            }
            let moved = p.now.0.distance_squared(p.old.0) > 1e-8;
            if (moved || !p.path.is_empty())
                && p.path.front().is_none_or(|q| p.age - q.w as f64 >= p.gap())
            {
                let settled = !moved
                    && p.path
                        .iter()
                        .all(|q| q.truncate().distance_squared(p.now.0) < 1e-6);
                if settled {
                    p.path.clear();
                } else {
                    if p.path.is_empty() {
                        // It stood here until now.
                        p.path.push_front(p.old.0.extend(p.age as f32 - dt));
                    }
                    p.path.push_front(p.now.0.extend(p.age as f32));
                    p.path.truncate(PATH - 1);
                }
            }
        }
        self.playing
            .retain(|p| !p.effect.over(p.age as f32, p.stopped as f32));
    }

    /// Everything to draw. `t` goes from the last step (0) to this one (1), and `poses` are the places of objects that move.
    pub fn items(&self, t: f32, dt: f32) -> Vec<Item> {
        self.playing
            .iter()
            .map(|p| {
                let at = p.old.0.lerp(p.now.0, t);
                let age = (p.age - ((1.0 - t) * dt * p.start.speed) as f64) as f32;
                let mut path: Vec<Vec4> = vec![];
                if !p.path.is_empty() {
                    path.push(at.extend(age));
                    path.extend(p.path.iter().filter(|q| q.w < age));
                }
                Item {
                    effect: p.effect.clone(),
                    at,
                    rot: p.old.1.slerp(p.now.1, t),
                    size: p.start.size,
                    tint: p.start.tint,
                    goal: p.goal.map(|g| p.old_goal.unwrap_or(g).lerp(g, t)),
                    age,
                    stopped: p.stopped as f32,
                    floor: p.floor,
                    seed: p.id.wrapping_mul(7477),
                    path,
                }
            })
            .collect()
    }
}

fn locate(p: &mut Playing, place: &impl Fn(u32) -> Option<(Vec3, Quat)>) {
    p.now = match p.start.on.and_then(place) {
        Some((at, rot)) => (at + rot * p.start.at, rot * p.start.rot),
        None if p.start.on.is_some() => p.now,
        None => (p.start.at, p.start.rot),
    };
    p.goal = match p.start.goal {
        Some(Goal::Object(id)) => place(id).map(|(at, _)| at).or(p.goal),
        Some(Goal::Place(at)) => Some(at),
        None => None,
    };
}

/// The colour that an object's tint gives its effect. White without one.
fn tint(o: &Object) -> Vec3 {
    o.effect_color.map_or(Vec3::ONE, tinted)
}

/// A colour that changes the hue but keeps the brightness.
pub fn tinted(c: Rgb) -> Vec3 {
    let c = c.linear();
    c / c.max_element().max(0.02)
}

/// How a scene looks while it is edited: endless effects go on, and the others start again and again.
pub fn of_scene(scene: &Scene, store: &Store, time: f64) -> Vec<Item> {
    scene
        .objects
        .iter()
        .filter(|o| o.visible)
        .filter_map(|o| {
            let effect = store.get(o.effect.as_deref()?)?;
            let (at, rot) = (o.pos() + o.quat() * Vec3::Y * o.effect_up, o.quat());
            let (age, round) = again(&effect, time + o.id as f64 * 0.37);
            let floor = if effect.needs_floor() {
                floor_below(scene, o, at)
            } else {
                -1.0e4
            };
            Some(Item {
                rot,
                size: o.effect_size,
                tint: tint(o),
                age,
                floor,
                seed: o.id.wrapping_mul(7477).wrapping_add(round),
                ..Item::new(effect, at)
            })
        })
        .collect()
}

/// Roughly where the ground is, without the physics of a running game.
fn floor_below(scene: &Scene, me: &Object, at: Vec3) -> f32 {
    let under = |o: &&Object| {
        let (d, half) = ((o.pos() - at).abs(), o.scale() * 0.5);
        o.id != me.id
            && o.solid
            && o.shape != Shape::None
            && o.rotation == [0.0; 3]
            && d.x <= half.x
            && d.z <= half.z
    };
    let tops = scene
        .objects
        .iter()
        .filter(under)
        .map(|o| o.position[1] + o.size[1] * 0.5)
        .filter(|y| *y <= at.y + 0.1);
    let land = scene
        .land
        .as_ref()
        .map(|l| l.height(glam::Vec2::new(at.x, at.z)))
        .filter(|y| *y <= at.y + 0.1);
    tops.chain(land)
        .fold(None, |a: Option<f32>, y| Some(a.map_or(y, |a| a.max(y))))
        .unwrap_or(me.position[1] - me.size[1] * 0.5)
}

/// Its age when it is played over and over, and the number of the round.
pub fn again(e: &Effect, time: f64) -> (f32, u32) {
    if e.endless {
        // A whole day later the numbers would get too coarse.
        return ((time % 40_000.0) as f32 + e.longest(), 0);
    }
    let round = e.whole() as f64 + 0.6;
    ((time % round) as f32, (time / round) as u32)
}

/// Lamps that burn along with effects.
pub fn lamps(items: &[Item]) -> impl Iterator<Item = crate::render::LightItem> + '_ {
    items.iter().filter_map(|i| {
        let l = i.effect.light.as_ref()?;
        let strength = i.effect.lamp(i.age, i.stopped, i.seed);
        (strength > 0.01).then(|| crate::render::LightItem {
            kind: crate::scene::LightKind::Point,
            pos: i.at + i.rot * Vec3::Y * l.height * i.size,
            dir: Vec3::NEG_Y,
            color: l.color.linear() * i.tint * strength,
            range: l.range * i.size.max(0.3),
            angle: 180.0,
            shadows: false,
            bounce: false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nowhere(_: u32) -> Option<(Vec3, Quat)> {
        None
    }

    #[test]
    fn they_follow_their_object_and_burn_out_when_it_is_gone() {
        let mut s = Show::default();
        let at =
            |x: f32| move |id: u32| (id == 5).then_some((Vec3::new(x, 1.0, 0.0), Quat::IDENTITY));
        let o = Object {
            id: 5,
            effect: Some("campfire".into()),
            effect_up: 0.5,
            ..Default::default()
        };
        s.of_object(&o, at(0.0), true).unwrap();
        assert!(s.playing[0].age > 2.0, "it looks as if it had been there");
        for i in 1..=60 {
            s.step(1.0 / 120.0, at(i as f32 * 0.05), |_, _| 0.0);
        }
        let i = &s.items(1.0, 1.0 / 120.0)[0];
        assert!((i.at - Vec3::new(3.0, 1.5, 0.0)).length() < 1e-4);
        assert!(
            i.path.len() > 2
                && i.path
                    .windows(2)
                    .all(|w| w[0].w > w[1].w && w[0].x >= w[1].x),
            "{:?}",
            i.path
        );
        assert_eq!(lamps(&s.items(1.0, 0.0)).count(), 1);
        s.leave(5);
        for _ in 0..1200 {
            s.step(1.0 / 120.0, nowhere, |_, _| 0.0);
        }
        assert!(s.playing.is_empty());
    }

    #[test]
    fn short_ones_end_by_themselves_and_there_are_never_too_many() {
        let mut s = Show::default();
        for _ in 0..MOST + 50 {
            s.start("coin-sparkle", Start::default(), nowhere).unwrap();
        }
        assert_eq!(s.playing.len(), MOST);
        for _ in 0..360 {
            s.step(1.0 / 120.0, nowhere, |_, _| 0.0);
        }
        assert!(s.playing.is_empty());
        assert!(
            s.start("no-such-thing", Start::default(), nowhere)
                .unwrap_err()
                .contains("campfire")
        );
    }
}

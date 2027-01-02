//! Building from inside the map: fly around in it, take hold of what you look at, put it somewhere else, and play from there at once.
//! The picture fills the window. Keys, mouse and gamepad come here as they are pressed, and the document changes the same way as by every other tool.

use super::scene::Thing;
use super::shelf::{self, Card, Did};
use super::view::{self, Lens};
use super::widgets::{self as w, LEAF, Palette, icon, look, spoken};
use super::{Action, Editor};
use crate::doc::Doc;
use crate::plan;
use crate::save::Way;
use crate::scene::{LightKind, Object, Shape};
use crate::snap::{self, GRID, REACH};
use crate::{character, foes, kit};
use egui::{Align2, Color32, Key, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use glam::{IVec2, Quat, Vec2, Vec3};
use railshot_front::home::Desk;

/// How far away something can be and still be taken.
const ARM: f32 = 120.0;
/// A button that is down for longer than this carries a thing only as long as it is held.
const PULL: f32 = 0.3;
const SLOTS: usize = 8;

/// Keys that are held down together with others.
#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What is in the hand.
struct Held {
    id: u32,
    /// Only here since it was taken, so putting it back takes it away.
    new: bool,
    /// Metres along the view to the point where it is held, and from there to its middle.
    far: f32,
    off: Vec3,
    /// Where it was, and where its middle would be if nothing had moved.
    from: Object,
    grab: Vec3,
    moved: bool,
    yaw: f32,
    tilt: f32,
    axis: Vec3,
    touches: [i8; 3],
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Fits,
    Blocks,
    Shapes,
    Lights,
    Models,
    People,
    Enemies,
}

pub struct Builder {
    held: Option<Held>,
    /// What one looks at.
    aim: Option<u32>,
    snap: bool,
    bar: Vec<Thing>,
    slot: Option<usize>,
    /// All pieces are shown, and the mouse is free to choose one.
    open: bool,
    tab: Tab,
    theme: Option<&'static str>,
    find: String,
    speed: Vec3,
    /// The view stands still, and the mouse turns what is held.
    turning: bool,
    /// The button that turns has also taken the thing, and lets it go again.
    only_turn: bool,
    /// For how long the button has been down that took something.
    pull: Option<f32>,
    hints: bool,
    /// An even light to work in, whatever the light of the game is.
    bright: bool,
    pad: bool,
    triggers: [bool; 2],
    said: Option<(String, f32)>,
    out: Vec<Action>,
}

/// Parts of a map that are everywhere, such as the ground. Who looks at them doesn't mean them.
fn is_ground(o: &Object) -> bool {
    let flat = o.size[1] < 0.35 && o.size[0].min(o.size[2]) > 2.5;
    o.name == "Plan" || o.locked && (o.shape == Shape::Box && o.data.contains_key(plan::MARK) || o.size[0].max(o.size[2]) > 14.0 || flat)
}

impl Editor {
    pub fn building(&self) -> bool {
        self.builder.is_some()
    }
    /// Somebody who builds in the dark wants a light.
    pub(super) fn bright(&self) -> bool {
        self.builder.as_ref().is_some_and(|b| b.bright)
    }
    /// The mouse moves the view, and isn't there to press buttons.
    pub fn takes_mouse(&self) -> bool {
        self.builder.as_ref().is_some_and(|b| !b.open)
    }
    /// What is in the hand isn't an undo step yet.
    pub fn carrying(&self) -> bool {
        self.builder.as_ref().is_some_and(|b| b.held.is_some())
    }

    /// Go into the map to build there.
    pub fn build(&mut self, doc: &Doc) {
        if self.builder.is_some() || !matches!(self.desk(), Some(Desk::Scene | Desk::Map)) {
            return;
        }
        let bar = pieces_for(doc).into_iter().take(SLOTS - 1).map(|b| Thing::Model(kit::model_name(&b, 1)));
        let bar = std::iter::once(Thing::Shape(Shape::Box)).chain(bar).collect();
        self.flying = false;
        self.speed = 9.0;
        // From high above, where a whole map is painted, down to where things can be reached.
        let v = self.view();
        let dir = v.rot * Vec3::NEG_Z;
        let hit = snap::ray(&doc.scene, &doc.library, v.eye, dir, 2000.0, roof);
        if let Some(h) = hit.filter(|h| h.far > 30.0) {
            let mut at = v.eye + dir * h.far;
            let level = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
            let mut eye = at - level * 9.0 + Vec3::Y * 5.0;
            // In a map it is a place where one can stand, with the longest view, and below the ceiling if there is one.
            if let Some(d) = plan::known(&doc.scene) {
                let p = plan::Plan::of(&d).0;
                let near = p.place(Vec2::new(at.x, at.z));
                if let Some(c) = p.all().filter(|c| p.open(*c)).min_by_key(|c| (*c - near).length_squared()) {
                    eye = p.at(c) + Vec3::Y * if d.closed { 2.4 } else { 4.5 };
                    let yaw = p.towards_middle(c).to_radians();
                    at = eye + Quat::from_rotation_y(yaw) * Vec3::new(0.0, if d.closed { -0.12 } else { -0.35 }, -1.0);
                }
            }
            let d = (at - eye).normalize();
            self.glide_to(eye, Quat::from_rotation_y((-d.x).atan2(-d.z)) * Quat::from_rotation_x(d.y.asin()));
        }
        self.builder = Some(Builder { held: None, aim: None, snap: true, bar, slot: None, open: false, tab: Tab::Fits, theme: None, find: String::new(), speed: Vec3::ZERO, turning: false, only_turn: false, pull: None, hints: true, bright: false, pad: false, triggers: [false; 2], said: None, out: vec![] });
    }
    /// Back to the page.
    pub fn stop_building(&mut self, doc: &mut Doc) {
        self.put_down(doc);
        if let Some(b) = self.builder.take() {
            self.scene.more.clear();
            doc.selected = b.aim;
        }
    }

    fn say_here(&mut self, words: impl Into<String>) {
        if let Some(b) = &mut self.builder {
            b.said = Some((words.into(), 2.6));
        }
    }
    fn hear_here(&mut self, sound: &str, volume: f32) {
        if let Some(b) = &mut self.builder {
            b.out.push(Action::Hear(sound.into(), volume));
        }
    }

    /// The mouse or the right stick turned. Says whether it turned something in the hand.
    pub(super) fn turn_held(&mut self, right: f32, down: f32) -> bool {
        let Some(h) = self.builder.as_mut().filter(|b| b.turning).and_then(|b| b.held.as_mut()) else { return false };
        h.yaw += right.to_degrees() * 1.6;
        h.tilt += down.to_degrees() * 1.6;
        true
    }

    /// A key, a mouse button or a button of a gamepad, by its name in scripts.
    pub fn press(&mut self, name: &str, down: bool, mods: Mods, doc: &mut Doc) {
        let Some(b) = &mut self.builder else { return };
        if down {
            b.pad = name.starts_with("pad_");
        }
        // The same on every device.
        let what = match name {
            "pad_rt" | "pad_a" => "mouse1",
            "pad_lt" | "r" => "mouse2",
            "pad_x" => "tab",
            "pad_y" | "mouse3" => "f",
            "pad_b" if b.held.is_none() => "x",
            "pad_b" => "escape",
            "delete" | "backspace" => "x",
            "pad_rs" => "g",
            "pad_start" => "b",
            n => n,
        };
        if b.open {
            if down && matches!(what, "tab" | "escape") {
                b.open = false;
            }
            return;
        }
        if !down {
            match what {
                "mouse1" if b.pull.take().is_some_and(|t| t > PULL) => self.put_down(doc),
                "mouse2" => {
                    b.turning = false;
                    if std::mem::take(&mut b.only_turn) {
                        self.put_down(doc);
                    }
                }
                _ => {}
            }
            return;
        }
        if mods.ctrl {
            match what {
                "z" if mods.shift => drop(self.back(doc, false)),
                "z" => drop(self.back(doc, true)),
                "y" => drop(self.back(doc, false)),
                "s" => {
                    self.put_down(doc);
                    let done = super::save(doc);
                    self.builder.as_mut().expect("just looked").out.push(done);
                }
                _ => {}
            }
            return;
        }
        match what {
            "mouse1" if b.held.is_some() => self.put_down(doc),
            "mouse1" => {
                if self.take_aimed(doc) {
                    self.builder.as_mut().expect("just looked").pull = Some(0.0);
                } else {
                    self.say_here("Nothing there to take. Tab shows all pieces");
                }
            }
            "mouse2" => {
                let had = b.held.is_some();
                if had || self.take_aimed(doc) {
                    let side = self.view().rot * Vec3::X;
                    let b = self.builder.as_mut().expect("just looked");
                    (b.turning, b.only_turn) = (true, !had);
                    if let Some(h) = b.held.as_mut().filter(|h| h.tilt == 0.0) {
                        // Tilts around the axis of the world that runs across the view.
                        h.axis = if side.x.abs() > side.z.abs() { Vec3::X * side.x.signum() } else { Vec3::Z * side.z.signum() };
                    }
                }
            }
            "f" => self.copy_it(doc),
            "x" => self.remove(doc),
            "escape" if b.held.is_some() => self.put_back(doc),
            "escape" | "b" => self.stop_building(doc),
            "tab" => {
                self.put_down(doc);
                let b = self.builder.as_mut().expect("just looked");
                (b.open, b.speed) = (true, Vec3::ZERO);
            }
            "g" => {
                b.snap = !b.snap;
                let words = if b.snap { "Snapping on" } else { "Snapping off: everything stays exactly where you put it" };
                self.say_here(words);
            }
            "h" => b.hints = !b.hints,
            "l" => {
                b.bright = !b.bright;
                let words = if b.bright { "A bright light to work in. The game keeps its own" } else { "The light of the game" };
                self.say_here(words);
            }
            "t" => self.weight(doc),
            "v" => self.let_down(doc),
            "q" | "e" => {
                if let Some(h) = &mut b.held {
                    h.yaw += if what == "q" { 45.0 } else { -45.0 };
                }
            }
            "pad_up" => self.resize(doc, 1.0, Mods::default()),
            "pad_down" => self.resize(doc, -1.0, Mods::default()),
            "pad_left" => drop(self.back(doc, true)),
            "pad_right" => drop(self.back(doc, false)),
            "pad_back" => b.out.push(Action::Play),
            n => {
                if let Some(i) = n.parse::<usize>().ok().filter(|i| (1..=b.bar.len()).contains(i)) {
                    let thing = b.bar[i - 1].clone();
                    self.bring(doc, &thing);
                    if let Some(b) = &mut self.builder {
                        b.slot = Some(i - 1);
                    }
                }
            }
        }
    }

    /// The wheel: nearer and further, or larger and smaller, or how fast one flies.
    pub fn wheel(&mut self, lines: f32, mods: Mods, doc: &mut Doc) {
        let Some(b) = self.builder.as_mut().filter(|b| !b.open) else { return };
        if mods.shift || mods.ctrl || mods.alt {
            self.resize(doc, lines, mods);
        } else if let Some(h) = &mut b.held {
            h.far = (h.far * 1.1f32.powf(lines)).clamp(1.0, ARM);
        } else {
            self.speed = (self.speed * 1.18f32.powf(lines)).clamp(1.0, 120.0);
            let words = format!("Flying at {} metres a second", w::plain(self.speed, 0));
            self.say_here(words);
        }
    }

    /// Time goes on. `wish` is right, up and back.
    pub fn step_building(&mut self, dt: f32, wish: Vec3, fast: bool, triggers: [f32; 2], doc: &mut Doc) {
        let Some(b) = &mut self.builder else { return };
        if let Some((_, left)) = &mut b.said {
            *left -= dt;
            if *left <= 0.0 {
                b.said = None;
            }
        }
        if let Some(t) = &mut b.pull {
            *t += dt;
        }
        // Triggers are buttons here. They let go a little later than they press.
        let now = [0, 1].map(|i| triggers[i] > if b.triggers[i] { 0.3 } else { 0.5 });
        let was = std::mem::replace(&mut b.triggers, now);
        for (i, name) in ["pad_lt", "pad_rt"].into_iter().enumerate() {
            if now[i] != was[i] {
                self.press(name, now[i], Mods::default(), doc);
            }
        }
        let rot = self.view().rot;
        let top = self.speed * if fast { 3.0 } else { 1.0 };
        let Some(b) = &mut self.builder else { return };
        let wish = if b.open { Vec3::ZERO } else { wish };
        let way = rot * Vec3::new(wish.x, 0.0, wish.z) + Vec3::Y * wish.y;
        // Quick to start and to stop, and still soft.
        b.speed += (way.clamp_length_max(1.0) * top - b.speed) * (1.0 - (-dt * 11.0).exp());
        if wish == Vec3::ZERO && b.speed.length() < 0.02 {
            b.speed = Vec3::ZERO;
        } else if wish != Vec3::ZERO {
            self.glide = None;
        }
        self.eye = (self.eye + b.speed * dt).clamp(Vec3::splat(-9000.0), Vec3::splat(9000.0));
        let (eye, dir) = (self.eye, rot * Vec3::NEG_Z);
        if b.held.is_none() {
            b.aim = looked_at(doc, eye, dir);
        } else {
            b.aim = None;
            self.carry(doc, Some(dt));
        }
    }

    /// Move what is in the hand to where it belongs now. Without a time it gets there at once.
    fn carry(&mut self, doc: &mut Doc, dt: Option<f32>) {
        let v = self.view();
        let (eye, dir) = (v.eye, v.rot * Vec3::NEG_Z);
        let Some(b) = &mut self.builder else { return };
        let Some(h) = &mut b.held else { return };
        let Some(now) = doc.scene.get(h.id).cloned() else { return b.held = None };
        let step = |v: f32| if b.snap { (v / 15.0).round() * 15.0 } else { v };
        let turn = Quat::from_axis_angle(h.axis, step(h.tilt).to_radians()) * Quat::from_rotation_y(step(h.yaw).to_radians()) * h.from.quat();
        let rotation = if h.yaw == 0.0 && h.tilt == 0.0 { h.from.rotation } else { view::degrees(turn) };
        let mut o = Object { rotation, ..now.clone() };
        let free = eye + dir * h.far + h.off;
        h.moved |= h.new || free.distance(h.grab) > 0.08;
        h.touches = [0; 3];
        if h.moved {
            let mut at = free;
            let mut keep = [false; 3];
            if b.snap {
                // It comes to rest on what one looks at, if that is nearer than the hand.
                o.position = free.to_array();
                let half = snap::half(&o);
                let id = h.id;
                let hit = snap::ray(&doc.scene, &doc.library, eye, dir, h.far + half.max_element(), |n| n.id == id || n.shape == Shape::None);
                if let Some(hit) = hit.filter(|t| t.far < h.far + half.dot(t.normal.abs())) {
                    let n = hit.normal;
                    at = eye + dir * hit.far + (h.off - n * h.off.dot(n)) + n * half.dot(n.abs());
                    if let Some(i) = (0..3).find(|i| n[*i].abs() > 0.98) {
                        keep[i] = true;
                        h.touches[i] = -n[i].signum() as i8;
                    }
                }
                // Against a wall it doesn't sink into the floor.
                if !keep[1] {
                    let high = at + Vec3::Y * half.y;
                    let floor = snap::ray(&doc.scene, &doc.library, high, Vec3::NEG_Y, half.y * 2.0, |n| n.id == id);
                    if let Some(f) = floor.filter(|f| f.normal.y > 0.9) {
                        at.y = high.y - f.far + half.y;
                        (keep[1], h.touches[1]) = (true, -1);
                    }
                }
                o.position = at.to_array();
                let fit = snap::fit(&doc.scene, &o, REACH, GRID, keep);
                at = fit.at;
                for i in 0..3 {
                    if !keep[i] {
                        h.touches[i] = fit.touches[i];
                    }
                }
            }
            o.position = at.to_array();
        } else {
            o.position = h.from.position;
        }
        if let Some(dt) = dt {
            // It glides after the view instead of jumping from place to place.
            let k = 1.0 - (-dt * 20.0).exp();
            let (to, old) = (o.pos(), now.pos());
            if to.distance(old) > 0.002 {
                o.position = old.lerp(to, k).to_array();
            }
            let (to, old) = (o.quat(), now.quat());
            if to.angle_between(old) > 0.004 {
                o.rotation = view::degrees(old.slerp(to, k));
            }
        }
        doc.edit_live(o);
    }

    fn hold_it(&mut self, doc: &mut Doc, o: Object, new: bool, far: f32, off: Vec3) {
        let v = self.view();
        let grab = v.eye + v.rot * Vec3::NEG_Z * far + off;
        doc.selected = Some(o.id);
        let Some(b) = &mut self.builder else { return };
        b.held = Some(Held { id: o.id, new, far, off, from: o, grab, moved: false, yaw: 0.0, tilt: 0.0, axis: Vec3::X, touches: [0; 3] });
        (b.aim, b.only_turn) = (None, false);
    }
    /// How far away something new is held, so that one can see all of it.
    fn reach(&self, o: &Object) -> f32 {
        (o.scale().length() * 1.15).clamp(3.5, 30.0)
    }

    fn take_aimed(&mut self, doc: &mut Doc) -> bool {
        let v = self.view();
        let (eye, dir) = (v.eye, v.rot * Vec3::NEG_Z);
        let Some(o) = looked_at(doc, eye, dir).and_then(|id| doc.scene.get(id)).cloned() else { return false };
        doc.commit();
        let far = snap::ray(&doc.scene, &doc.library, eye, dir, ARM, |n| n.id != o.id).map_or(eye.distance(o.pos()), |h| h.far).max(0.5);
        let off = o.pos() - (eye + dir * far);
        self.hold_it(doc, o, false, far, off);
        self.hear_here("hover", 0.5);
        true
    }

    /// Put a new one into the hand.
    fn bring(&mut self, doc: &mut Doc, thing: &Thing) {
        self.put_down(doc);
        let at = self.eye + self.view().rot * Vec3::NEG_Z * 6.0;
        doc.commit();
        if let Err(e) = self.put(doc, thing, Some(at)) {
            return self.say_here(e);
        }
        // Putting it in and setting it down are one undo step.
        doc.go_on();
        let Some(o) = doc.selected.and_then(|id| doc.scene.get(id)).cloned() else { return };
        // It looks at whoever brings it, in right angles.
        let yaw = (self.yaw.to_degrees() / 90.0).round() * 90.0;
        let o = Object { rotation: [o.rotation[0], yaw.rem_euclid(360.0), o.rotation[2]], ..o };
        doc.edit_live(o.clone());
        // It goes to where one looks, if that isn't too far away to see what it does there.
        let v = self.view();
        let near = self.reach(&o);
        let far = snap::ray(&doc.scene, &doc.library, v.eye, v.rot * Vec3::NEG_Z, near.max(18.0), |n| n.id == o.id).map_or(near, |h| h.far.max(near));
        self.hold_it(doc, o, true, far, Vec3::ZERO);
        self.carry(doc, None);
        self.hear_here("hover", 0.5);
    }

    /// Set it down where it is now.
    fn put_down(&mut self, doc: &mut Doc) {
        if !self.carrying() {
            return;
        }
        self.carry(doc, None);
        doc.commit();
        let Some(b) = &mut self.builder else { return };
        let moved = b.held.take().is_some_and(|h| h.moved || h.yaw != 0.0 || h.tilt != 0.0);
        (b.turning, b.only_turn, b.pull) = (false, false, None);
        if moved {
            self.hear_here("hit/soft", 0.45);
        }
    }
    /// As if it had never been taken.
    fn put_back(&mut self, doc: &mut Doc) {
        if let Some(b) = &mut self.builder
            && b.held.take().is_some()
        {
            (b.turning, b.only_turn, b.pull) = (false, false, None);
            doc.give_back();
        }
    }

    /// Another one like it: what is in the hand stays here, and its copy goes on.
    fn copy_it(&mut self, doc: &mut Doc) {
        let v = self.view();
        let Some(b) = &self.builder else { return };
        let (id, far, off) = match &b.held {
            Some(h) => (Some(h.id), h.far, h.off),
            None => (b.aim, 0.0, Vec3::ZERO),
        };
        let Some(id) = id else { return self.say_here("Look at something to copy it") };
        self.put_down(doc);
        let Some(mut o) = doc.scene.get(id).cloned() else { return };
        let (far, off) = if far > 0.0 { (far, off) } else {
            let far = v.eye.distance(o.pos());
            (far, o.pos() - v.eye - v.rot * Vec3::NEG_Z * far)
        };
        // A copy of a part of the plan belongs to whoever made it, and the plan leaves it alone.
        o.data.remove(plan::MARK);
        o.locked = false;
        match doc.edit_all_live(|s, _| Ok(s.add(o))) {
            Ok(id) => {
                let Some(o) = doc.scene.get(id).cloned() else { return };
                self.hold_it(doc, o, true, far, off);
                self.hear_here("click", 0.5);
            }
            Err(e) => self.say_here(e),
        }
    }

    fn remove(&mut self, doc: &mut Doc) {
        let Some(b) = &mut self.builder else { return };
        let id = match b.held.take() {
            Some(h) if h.new => {
                (b.turning, b.only_turn, b.pull) = (false, false, None);
                doc.give_back();
                return self.hear_here("whoosh", 0.3);
            }
            Some(h) => {
                (b.turning, b.only_turn, b.pull) = (false, false, None);
                doc.give_back();
                Some(h.id)
            }
            None => b.aim.take(),
        };
        let Some(id) = id else { return self.say_here("Look at something to remove it") };
        let _ = doc.edit(|s, _| {
            s.objects.retain(|o| o.id != id);
            Ok(())
        });
        self.hear_here("whoosh", 0.3);
    }

    fn back(&mut self, doc: &mut Doc, undo: bool) -> bool {
        if self.carrying() {
            self.put_back(doc);
            return true;
        }
        let done = if undo { doc.undo() } else { doc.redo() };
        self.say_here(match (undo, done) {
            (true, true) => "Undone",
            (false, true) => "Done again",
            (true, false) => "Nothing to undo",
            (false, false) => "Nothing to do again",
        });
        done
    }

    /// Change something of what is held, or of what one looks at.
    fn with_one(&mut self, doc: &mut Doc, change: impl FnOnce(&mut Object)) -> bool {
        let Some(b) = &mut self.builder else { return false };
        let Some(id) = b.held.as_ref().map(|h| h.id).or(b.aim) else { return false };
        let Some(mut o) = doc.scene.get(id).cloned() else { return false };
        change(&mut o);
        doc.edit_live(o);
        true
    }
    /// Straight down, until it stands on something.
    fn let_down(&mut self, doc: &mut Doc) {
        let Some(b) = &self.builder else { return };
        let id = b.held.as_ref().map(|h| h.id).or(b.aim);
        self.put_down(doc);
        let Some(o) = id.and_then(|id| doc.scene.get(id)).cloned() else { return self.say_here("Look at something first") };
        let half = snap::half(&o);
        let hit = snap::ray(&doc.scene, &doc.library, o.pos(), Vec3::NEG_Y, 500.0, |n| n.id == o.id);
        let Some(hit) = hit else { return self.say_here("There is nothing below it") };
        let mut new = o.clone();
        new.position[1] += half.y - hit.far;
        doc.edit_live(new);
        doc.commit();
        self.hear_here("hit/soft", 0.45);
    }
    /// Stays where it is, or falls and can be pushed, or lets everybody through.
    fn weight(&mut self, doc: &mut Doc) {
        let mut words = "Look at something first";
        self.with_one(doc, |o| {
            (o.solid, o.dynamic, words) = match (o.solid, o.dynamic) {
                (true, false) => (true, true, "Falls and can be pushed"),
                (_, true) => (false, false, "One can walk through it"),
                _ => (true, false, "Stays where it is"),
            };
        });
        self.say_here(words);
    }
    fn resize(&mut self, doc: &mut Doc, lines: f32, mods: Mods) {
        let side = self.view().rot * Vec3::X;
        let snaps = self.builder.as_ref().is_some_and(|b| b.snap);
        let mut words = String::from("Look at something first");
        self.with_one(doc, |o| {
            if mods.ctrl || mods.alt {
                // One side only: the one that runs across the view, or the height.
                let want = if mods.alt { Vec3::Y } else { side };
                let turn = o.quat();
                let i = (0..3).max_by(|a, b| (turn * Vec3::AXES[*a]).dot(want).abs().total_cmp(&(turn * Vec3::AXES[*b]).dot(want).abs())).unwrap_or(0);
                let (old, step) = (o.size[i], if snaps { GRID } else { 0.05 });
                let new = (old + step * lines).clamp(0.05, 400.0);
                o.size[i] = new;
                // The other end of it stays on the ground.
                if (turn * Vec3::AXES[i]).y.abs() > 0.9 {
                    o.position[1] += (new - old) * 0.5;
                }
            } else {
                let k = 1.05f32.powf(lines);
                let size = o.size.map(|v| v * k);
                if size.iter().all(|v| (0.02..=400.0).contains(v)) {
                    o.position[1] += (size[1] - o.size[1]) * 0.5;
                    o.size = size;
                }
            }
            words = sizes(o.size);
        });
        self.say_here(words);
    }

    /// Where a game begins that is played from here: below the eye, on the ground.
    pub fn start_here(&self, doc: &Doc) -> Way {
        if self.builder.is_none() {
            return Way::default();
        }
        let yaw = Some(self.yaw.to_degrees());
        let mut eye = self.eye;
        // Above a wall or the edge of a map nobody can stand, so it is the nearest place where one can.
        if let Some(d) = plan::known(&doc.scene) {
            let p = plan::Plan::of(&d).0;
            let here = p.place(Vec2::new(eye.x, eye.z));
            if !p.open(here) {
                let near = p.all().filter(|c| p.open(*c)).min_by_key(|c| (*c - here).length_squared());
                if let Some(at) = near.map(|c: IVec2| p.at(c)) {
                    eye = Vec3::new(at.x, eye.y.max(at.y + 1.8), at.z);
                }
            }
        }
        let hit = snap::ray(&doc.scene, &doc.library, eye, Vec3::NEG_Y, 3000.0, |o| roof(o) || !o.solid);
        Way { at: hit.map(|h| (eye - Vec3::Y * (h.far - 0.05)).to_array()), yaw, ..Default::default() }
    }
    /// Playing has ended: build on where the player stood.
    pub fn build_on(&mut self, v: crate::render::View) {
        if self.builder.is_some() && v.eye.is_finite() {
            self.glide = None;
            self.eye = v.eye;
            self.turn_to(v.rot * Vec3::NEG_Z);
        }
    }

    /// The button on a page that leads in here.
    pub(super) fn way_in(&mut self, ui: &mut Ui, at: Pos2) {
        let c = self.colours;
        let g = look::galley(ui.painter(), "Build inside", 15.0, 600.0, c.on_main, f32::INFINITY);
        let r = Rect::from_center_size(at, vec2(g.size().x + 92.0, 40.0));
        let a = look::tap(ui, "Build inside", r);
        let p = ui.painter();
        look::shadow(p, &c, r, 20.0, 8, 24, 0.22);
        p.rect_filled(r, look::round(20.0), look::hover(&c, c.main, look::lit(ui, &a)));
        look::icon(p, icon::CUBE, pos2(r.left() + 24.0, r.center().y), 18.0, 1.8, c.main_icon);
        p.galley(pos2(r.left() + 42.0, r.center().y - g.size().y * 0.5), g, c.on_main);
        look::text(p, pos2(r.right() - 20.0, r.center().y), Align2::CENTER_CENTER, "B", 13.0, 600.0, c.on_main.gamma_multiply(0.7));
        look::focus(p, &a, r, 20.0);
        if a.on_hover_ui(|ui| w::tip(ui, &c, "Fly through the map, take what you look at and put it somewhere else, and play from where you are")).clicked() {
            self.wants_in = true;
        }
    }

    /// The whole window while somebody builds.
    pub(super) fn builder_view(&mut self, ui: &mut Ui, doc: &mut Doc, ready: bool, actions: &mut Vec<Action>) {
        let all = ui.ctx().content_rect();
        self.view = all;
        let p = ui.painter().clone();
        match self.picture.filter(|_| ready) {
            Some(t) => look::picture(&p, (t, all.size()), all, 0.0, Color32::WHITE),
            None => {
                p.rect_filled(all, 0.0, Color32::from_gray(0x10));
                super::filling(ui, all.center(), self.time);
            }
        }
        let Some(b) = &mut self.builder else { return };
        actions.append(&mut b.out);
        let lens = Lens { view: self.view(), rect: all };
        self.outlines(&p, &lens, doc);
        self.signs(ui, all, doc);
        if self.builder.as_ref().is_some_and(|b| b.open) {
            self.pieces(ui, all, doc);
        }
    }

    /// Lines in the place itself: around what is meant, and down to the ground.
    fn outlines(&self, p: &egui::Painter, lens: &Lens, doc: &Doc) {
        let Some(b) = &self.builder else { return };
        for o in doc.scene.objects.iter().filter(|o| o.shape == Shape::None && o.light.is_some()) {
            if let Some(at) = lens.point(o.pos()).filter(|_| self.eye.distance(o.pos()) < 40.0) {
                let on = b.aim == Some(o.id) || b.held.as_ref().is_some_and(|h| h.id == o.id);
                p.circle_filled(at, 13.0, Color32::from_black_alpha(150));
                look::icon(p, icon::LAMP, at, 16.0, 1.8, if on { look::ORANGE } else { Color32::WHITE });
            }
        }
        if let Some(o) = b.aim.and_then(|id| doc.scene.get(id)) {
            view::outline(p, lens, o, true);
        }
        let Some((h, o)) = b.held.as_ref().and_then(|h| Some((h, doc.scene.get(h.id)?))) else { return };
        view::outline(p, lens, o, true);
        let (at, half) = (o.pos(), snap::half(o));
        for i in (0..3).filter(|i| h.touches[*i] != 0) {
            // The side that stands against something.
            let (u, v) = (Vec3::AXES[(i + 1) % 3] * half[(i + 1) % 3], Vec3::AXES[(i + 2) % 3] * half[(i + 2) % 3]);
            let m = at + Vec3::AXES[i] * half[i] * h.touches[i] as f32;
            let all = [m - u - v, m + u - v, m + u + v, m - u + v];
            for k in 0..4 {
                if let Some(l) = lens.line(all[k], all[(k + 1) % 4]) {
                    p.line_segment(l, Stroke::new(3.0, LEAF));
                }
            }
        }
        // How high it hangs.
        let foot = at - Vec3::Y * half.y;
        let down = snap::ray(&doc.scene, &doc.library, foot + Vec3::Y * 0.01, Vec3::NEG_Y, 200.0, |n| n.id == o.id).map(|t| t.far - 0.01);
        if let Some(far) = down.filter(|f| *f > 0.12) {
            let ground = foot - Vec3::Y * far;
            if let Some([a, e]) = lens.line(foot, ground) {
                p.extend(egui::Shape::dashed_line(&[a, e], Stroke::new(2.0, Color32::from_white_alpha(200)), 7.0, 6.0));
                sign(p, a.lerp(e, 0.5) + vec2(12.0, 0.0), Align2::LEFT_CENTER, &format!("{} m", w::plain(far, 2)), 13.0);
            }
        }
    }

    /// What lies over the picture: the middle, what is meant, the pieces at hand and the keys.
    fn signs(&mut self, ui: &mut Ui, all: Rect, doc: &Doc) {
        let p = ui.painter().clone();
        let Some(b) = &self.builder else { return };
        let (held, aim, pad, wide) = (b.held.is_some(), b.aim, b.pad, all.width());
        let m = all.center();
        if !b.open {
            let on = held || aim.is_some();
            let (r, color) = if on { (13.0, look::ORANGE) } else { (7.0, Color32::WHITE) };
            p.circle_stroke(m, r, Stroke::new(4.0, Color32::from_black_alpha(90)));
            p.circle_stroke(m, r, Stroke::new(2.0, color));
            p.circle_filled(m, 2.0, color);
        }
        let one = b.held.as_ref().map(|h| h.id).or(aim).and_then(|id| doc.scene.get(id));
        let mut y = m.y + 46.0;
        if let Some(o) = one {
            let name = if o.name.is_empty() { o.shape.label() } else { &o.name };
            let kind = if o.dynamic { ", can be pushed" } else if !o.solid && o.shape != Shape::None { ", one walks through it" } else { "" };
            y = sign(&p, pos2(m.x, y), Align2::CENTER_CENTER, &format!("{}   {}{kind}", called(name), sizes(o.size)), 14.5).bottom() + 22.0;
        }
        if let Some((words, left)) = &b.said {
            let g = look::galley(&p, words, 15.0, 600.0, Color32::WHITE.gamma_multiply((left * 3.0).min(1.0)), 520.0);
            let r = Rect::from_center_size(pos2(m.x, y + 4.0), g.size() + vec2(32.0, 18.0));
            p.rect_filled(r, look::round(18.0), Color32::from_black_alpha((left * 540.0).min(180.0) as u8));
            p.galley(r.center() - g.size() * 0.5, g, Color32::WHITE);
        }

        let top = all.top() + 34.0;
        let words = format!("Building   {} things   {}", doc.scene.objects.len(), if b.snap { "snapping on" } else { "snapping off" });
        sign(&p, pos2(m.x, top), Align2::CENTER_CENTER, &words, 14.5);
        let ways: &[(&str, &str)] = if pad { &[("Back", "Play from here"), ("Start", "Back to the page")] } else { &[("F1", "Play from here"), ("B", "Back to the page")] };
        let mut x = all.right() - 20.0;
        for (key, words) in ways {
            x = keyed(&p, pos2(x, top), true, key, words) - 14.0;
        }

        if b.hints {
            let list: &[(&str, &str)] = match (held, pad) {
                (true, false) => &[("Left mouse", "Set it down"), ("Right mouse", "Turn it"), ("Q E", "An eighth of a turn"), ("Wheel", "Nearer, further"), ("Shift Wheel", "Larger, smaller"), ("Ctrl Wheel", "Wider"), ("Alt Wheel", "Taller"), ("F", "Leave one here, go on with another"), ("X", "Remove it"), ("V", "Down to the ground"), ("T", "How it stands"), ("G", "Snapping"), ("Esc", "Put it back")],
                (false, false) => &[("W A S D", "Fly"), ("Space C", "Up, down"), ("Shift", "Faster"), ("Left mouse", "Take it"), ("Right mouse", "Turn it"), ("F", "Copy it"), ("X", "Remove it"), ("1 - 8", "Take a piece"), ("Tab", "All pieces"), ("Ctrl Z", "Undo"), ("L", "Bright light"), ("H", "Hide this")],
                (true, true) => &[("RT", "Set it down"), ("LT", "Turn it with the right stick"), ("Up Down", "Larger, smaller"), ("Y", "Leave one here, go on with another"), ("B", "Put it back"), ("RS", "Snapping")],
                (false, true) => &[("LS", "Fly"), ("RB LB", "Up, down"), ("RT", "Take it"), ("LT", "Turn it"), ("Y", "Copy it"), ("B", "Remove it"), ("X", "All pieces"), ("Left Right", "Undo, redo")],
            };
            let mut y = all.bottom() - 26.0 - (list.len() as f32 - 1.0) * 30.0;
            for (key, words) in list {
                keyed(&p, pos2(all.left() + 20.0, y), false, key, words);
                y += 30.0;
            }
        }

        // The pieces at hand.
        let (bar, slot) = (b.bar.clone(), b.slot.filter(|_| held));
        let side = ((wide - 760.0) / bar.len().max(1) as f32).clamp(54.0, 84.0);
        let total = side * bar.len() as f32 + 8.0 * (bar.len() as f32 - 1.0);
        let mut x = m.x - total * 0.5;
        for (i, thing) in bar.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, all.bottom() - side - 20.0), vec2(side, side));
            let (name, path, model) = about(thing);
            p.rect_filled(r, look::round(16.0), Color32::from_black_alpha(150));
            match model.and_then(|m| self.picture_of(ui, doc, &m)) {
                Some(t) => look::picture(&p, t, r.shrink(4.0), 13.0, Color32::WHITE),
                None => {
                    look::icon(&p, path, r.center() - vec2(0.0, 4.0), side * 0.4, 1.7, Color32::WHITE);
                    look::text(&p, pos2(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, &name, 11.0, 550.0, Color32::WHITE);
                }
            }
            if slot == Some(i) {
                p.rect_stroke(r, look::round(16.0), Stroke::new(3.0, look::ORANGE), StrokeKind::Inside);
            }
            p.circle_filled(r.left_top() + vec2(13.0, 13.0), 9.5, Color32::from_black_alpha(190));
            look::text(&p, r.left_top() + vec2(13.0, 13.0), Align2::CENTER_CENTER, &(i + 1).to_string(), 12.0, 650.0, Color32::WHITE);
            x += side + 8.0;
        }
    }

    /// All pieces there are, to choose one with the mouse.
    fn pieces(&mut self, ui: &mut Ui, all: Rect, doc: &mut Doc) {
        let c: Palette = self.colours;
        ui.painter().rect_filled(all, 0.0, Color32::from_black_alpha(90));
        let behind = ui.interact(all, ui.scope_id().with("behind pieces"), Sense::click());
        let r = Rect::from_center_size(all.center(), vec2((all.width() - 80.0).min(1060.0), (all.height() - 120.0).min(680.0)));
        w::float(ui, &c, r, 30.0);
        let Some(b) = &mut self.builder else { return };
        let old = b.tab;
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(r.min + vec2(22.0, 18.0), vec2(r.width() - 300.0, 40.0))).id_salt("tabs"), |ui| {
            w::choice(ui, &c, "", &mut b.tab, &[(Tab::Fits, "For this map"), (Tab::Blocks, "Blocks"), (Tab::Shapes, "Shapes"), (Tab::Lights, "Lights"), (Tab::People, "Characters"), (Tab::Enemies, "Enemies"), (Tab::Models, "Your models")]);
        });
        if old != b.tab {
            b.find.clear();
        }
        let find = Rect::from_min_size(pos2(r.right() - 250.0, r.top() + 18.0), vec2(228.0, 38.0));
        let typed = w::field(ui, &c, find, &mut b.find, "Find", Some(icon::SEARCH));
        let words = b.find.trim().to_lowercase();
        let mut top = r.top() + 70.0;
        if b.tab == Tab::Blocks && words.is_empty() {
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(r.left() + 22.0, top), vec2(r.width() - 44.0, 30.0))).id_salt("kinds"), |ui| {
                ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for t in std::iter::once(None).chain(super::blocks::themes().into_iter().map(Some)) {
                            if super::scene::chip(ui, &c, &t.map_or("All".into(), spoken), b.theme == t) {
                                b.theme = t;
                            }
                        }
                    });
                });
            });
            top += 42.0;
        }
        let (tab, theme) = (b.tab, b.theme);
        let block = |b: &kit::Block| (Thing::Model(kit::model_name(b.name, 1)), b.about.to_string());
        let blocks = || kit::all().filter(|b| !b.theme.is_empty());
        let models = |people: bool| doc.model_files().into_iter().filter(move |m| m.starts_with(character::PREFIX) == people).map(|m| (Thing::Model(m), String::new()));
        let list: Vec<(Thing, String)> = match tab {
            // Whoever searches wants it from anywhere.
            _ if !words.is_empty() && matches!(tab, Tab::Fits | Tab::Blocks) => blocks().map(block).collect(),
            Tab::Fits => pieces_for(doc).iter().filter_map(|n| kit::find(n)).map(block).collect(),
            Tab::Blocks => blocks().filter(|b| theme.is_none_or(|t| t == b.theme)).map(block).collect(),
            Tab::Shapes => Shape::ALL.into_iter().filter(|s| !matches!(s, Shape::None | Shape::Model)).map(|s| (Thing::Shape(s), "Hold Ctrl or Alt and turn the wheel to make it wider or taller".into())).collect(),
            Tab::Lights => vec![(Thing::Light(LightKind::Point), "Shines all around".into()), (Thing::Light(LightKind::Spot), "Shines down in a cone".into())],
            Tab::Models => models(false).collect(),
            Tab::People => models(true).collect(),
            Tab::Enemies => foes::KINDS.iter().enumerate().map(|(i, k)| (Thing::Enemy(i), k.about.to_string())).collect(),
        };
        let found: Vec<usize> = (0..list.len()).filter(|i| words.is_empty() || about(&list[*i].0).0.to_lowercase().contains(&words) || list[*i].1.to_lowercase().contains(&words)).collect();
        let place = Rect::from_min_max(pos2(r.left() + 22.0, top), r.max - vec2(14.0, 46.0));
        let empty = if tab == Tab::Models && words.is_empty() { "Models that you import show up here" } else { "Nothing is called that" };
        let did = shelf::show(ui, &c, place, ("pieces", tab as u8, theme, &words), &found, empty, |i| {
            let (name, path, _) = about(&list[i].0);
            Card { title: name, about: if list[i].1.is_empty() { "Press to take it".into() } else { list[i].1.clone() }, icon: path, chosen: false, ticked: None }
        }, |ui, i| about(&list[i].0).2.and_then(|m| self.picture_of(ui, doc, &m)));
        look::text(ui.painter(), pos2(r.center().x, r.bottom() - 22.0), Align2::CENTER_CENTER, "Press a piece to take it into the hand. It is also kept below, under a number. Tab closes this", 13.5, 450.0, c.muted);
        let first = (typed.has_focus() || typed.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
        let chosen = match did {
            Some(Did::Choose(i) | Did::Tick(i)) => Some(i),
            None => found.first().copied().filter(|_| first && !words.is_empty()),
        };
        if let Some(i) = chosen {
            self.choose_piece(doc, list[i].0.clone());
        } else if behind.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| !r.contains(p)) {
            self.builder.as_mut().expect("just looked").open = false;
        }
    }

    /// Take a piece from the list into the hand, and keep it under a number.
    fn choose_piece(&mut self, doc: &mut Doc, thing: Thing) {
        let Some(b) = &mut self.builder else { return };
        b.open = false;
        let at = match b.bar.iter().position(|t| *t == thing) {
            Some(i) => i,
            None => {
                // The newest stands first, and the one that came longest ago goes.
                b.bar.insert(0, thing.clone());
                b.bar.truncate(SLOTS);
                0
            }
        };
        self.bring(doc, &thing);
        if let Some(b) = &mut self.builder {
            b.slot = Some(at);
        }
    }

    #[cfg(test)]
    pub fn in_hand(&self) -> Option<u32> {
        self.builder.as_ref().and_then(|b| b.held.as_ref()).map(|h| h.id)
    }
}

fn roof(o: &Object) -> bool {
    o.name == "Roof" && o.data.contains_key(plan::MARK)
}

/// What the view points at, if it is something to take. Lights have no shape and count by the place of their lamp.
fn looked_at(doc: &Doc, eye: Vec3, dir: Vec3) -> Option<u32> {
    let hit = snap::ray(&doc.scene, &doc.library, eye, dir, ARM, |_| false);
    let lamp = doc.scene.objects.iter().filter(|o| o.shape == Shape::None && o.light.is_some()).filter_map(|o| {
        let t = (o.pos() - eye).dot(dir);
        (t > 0.3 && t < 40.0 && (eye + dir * t).distance(o.pos()) < 0.12 + t * 0.02).then_some((t, o.id))
    });
    let lamp = lamp.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|l| hit.is_none_or(|h| l.0 < h.far));
    lamp.map(|l| l.1).or(hit.and_then(|h| h.id)).filter(|id| doc.scene.get(*id).is_some_and(|o| !is_ground(o)))
}

/// Blocks that belong to this map: those of its place, and those that stand in it.
fn pieces_for(doc: &Doc) -> Vec<String> {
    let mut all = plan::known(&doc.scene).and_then(|d| plan::build::place(&d.place).ok()).map_or(vec![], |p| p.favourites());
    let mut used: Vec<(usize, &str)> = vec![];
    for name in doc.scene.objects.iter().filter_map(|o| o.model.as_deref()?.strip_prefix(kit::PREFIX)?.split('/').next()) {
        match used.iter_mut().find(|u| u.1 == name) {
            Some(u) => u.0 += 1,
            None => used.push((1, name)),
        }
    }
    used.sort_by_key(|u| std::cmp::Reverse(u.0));
    let usual = ["crate", "barrel", "garden-wall", "stone-stairs", "oak-tree", "bush", "rock", "wall-torch"];
    for name in used.into_iter().map(|u| u.1).chain(usual) {
        if kit::find(name).is_some_and(|b| !b.theme.is_empty()) && !all.iter().any(|a| a == name) {
            all.push(name.into());
        }
    }
    all
}

/// The name, the icon and the model of a picture.
fn about(t: &Thing) -> (String, &'static str, Option<String>) {
    match t {
        Thing::Shape(s) => (s.label().into(), super::scene::shape_of(*s), None),
        Thing::Light(LightKind::Spot) => ("Lamp".into(), icon::LAMP, None),
        Thing::Light(_) => ("Light".into(), icon::SUN, None),
        Thing::Model(m) => (called(m.strip_prefix(kit::PREFIX).and_then(|n| n.split('/').next()).unwrap_or(m)), icon::CUBE, Some(m.clone())),
        Thing::Enemy(i) => (foes::KINDS[*i].label.into(), icon::PEOPLE, Some(foes::KINDS[*i].model())),
        Thing::Lane(_) | Thing::Weapon(_) => (String::new(), icon::CUBE, None),
    }
}

/// Names of blocks begin with what they are made for, which nobody needs to read here.
fn called(name: &str) -> String {
    spoken(["tac-", "Tac "].iter().find_map(|p| name.strip_prefix(p)).unwrap_or(name))
}

fn sizes(s: [f32; 3]) -> String {
    let [x, y, z] = s.map(|v| w::plain(v, 2));
    format!("{x} x {y} x {z} m")
}

/// Words on a dark pill, to be read over every picture.
fn sign(p: &egui::Painter, at: Pos2, align: Align2, words: &str, size: f32) -> Rect {
    let g = look::galley(p, words, size, 550.0, Color32::WHITE, f32::INFINITY);
    let r = align.anchor_size(at, g.size() + vec2(24.0, 12.0));
    p.rect_filled(r, look::round(r.height() * 0.5), Color32::from_black_alpha(165));
    p.galley(r.min + vec2(12.0, 6.0), g, Color32::WHITE);
    r
}
/// A key and what it does. Gives back the far end.
fn keyed(p: &egui::Painter, at: Pos2, from_right: bool, key: &str, words: &str) -> f32 {
    let k = look::galley(p, key, 12.5, 650.0, Color32::from_gray(0x14), f32::INFINITY);
    let g = look::galley(p, words, 13.5, 500.0, Color32::WHITE, f32::INFINITY);
    let (kw, width) = (k.size().x + 14.0, k.size().x + g.size().x + 38.0);
    let left = if from_right { at.x - width } else { at.x };
    let r = Rect::from_min_size(pos2(left, at.y - 13.0), vec2(width, 26.0));
    p.rect_filled(r, look::round(13.0), Color32::from_black_alpha(150));
    let cap = Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(kw, 20.0));
    p.rect_filled(cap, look::round(10.0), Color32::from_white_alpha(235));
    p.galley(cap.center() - k.size() * 0.5, k, Color32::BLACK);
    p.galley(pos2(cap.right() + 9.0, r.center().y - g.size().y * 0.5), g, Color32::WHITE);
    if from_right { left } else { r.right() }
}

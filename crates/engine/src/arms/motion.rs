//! Every movement of a weapon written down: where its parts, both hands with every finger, the arms and what a skin adds are at each
//! picture. It is taken from the script `gun` while it runs on the stage of `show.rs`, so whoever plays it back moves as games do.

use super::show::{Held, Show};
use super::skin;
use crate::doc::Doc;
use crate::editor::stage::Back;
use glam::{Mat4, Quat, Vec3};

/// A part of what the player holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// body, magazine, action, hands, left, arm, left-arm, or piece-0 and so on, in the order of the skin's places.
    pub name: String,
    pub model: String,
}

/// Where a part is, seen from the eye: X to the right, Y up and -Z ahead, in metres. `at` is where the origin of its model is,
/// so that a corner of the model goes to `at + rot * ((corner * model.size + model.centre) * size)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub rot: Quat,
    /// 1 as it was made. Parts that come and go get small.
    pub size: f32,
    pub seen: bool,
}

/// One picture.
#[derive(Clone, Debug)]
pub struct Frame {
    /// In the order of `Take::parts`.
    pub places: Vec<Place>,
    /// The bones of the right and the left hand, named in `hand::BONES`, in the space of the hand's model measured from its middle:
    /// a corner goes to `bone * inverse of the bone at rest * corner` and from there to where the hand is. Empty for a hand that isn't there.
    pub fingers: [Vec<Mat4>; 2],
    /// How much of a skin has appeared, and how bright it is, from 0 to 4.
    pub reveal: f32,
    pub light: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Take {
    pub seconds: f32,
    /// Pictures a second. The first is the beginning of the moment.
    pub rate: f32,
    pub parts: Vec<Part>,
    pub frames: Vec<Frame>,
    /// What is heard, and when.
    pub sounds: Vec<(f32, String, f32)>,
}

/// A weapon whose movements are to be written down. Making it takes a few seconds, as the fingers are fitted to the weapon.
pub struct Recorder {
    show: Show,
    parts: Vec<(Part, u32, Vec3, Vec3)>,
}

impl Recorder {
    /// `skin` is a skin's name or the number of a finish.
    pub fn new(doc: &mut Doc, weapon: &str, skin: &str) -> Result<Self, String> {
        let show = Show::new(doc, Held { weapon: weapon.into(), skin: skin.into(), charm: String::new() }, "", Back::Studio)?;
        let scene = show.scene();
        let data = scene.objects.iter().find(|o| o.script.as_deref() == Some(super::SCRIPT)).and_then(|o| o.data.get("weapons")?.get(0)).ok_or("there is no weapon in the hands")?;
        let named = ["body", "magazine", "action", "hands", "left", "arm", "left-arm"].into_iter().map(|p| (p.to_string(), &data["parts"][p]["id"]));
        let pieces = data["pieces"].as_array().into_iter().flatten().enumerate().map(|(i, p)| (format!("piece-{i}"), &p["id"]));
        let parts = named.chain(pieces).filter_map(|(name, id)| {
            let id = id.as_u64()? as u32;
            let o = scene.objects.iter().find(|o| o.id == id)?;
            let model = o.model.clone()?;
            let m = &doc.library.models[doc.library.find(&model)?].1;
            Some((Part { name, model }, id, m.centre, m.size))
        }).collect();
        Ok(Self { show, parts })
    }

    /// What a skin lets turn or float all the time stands still, for those who add that themselves.
    pub fn keep_still(&mut self) {
        self.show.keep_still();
    }

    /// Everything from the beginning of a moment on. An empty name is somebody who only holds the weapon, and `aims` looks through its sight.
    pub fn take(&mut self, doc: &Doc, moment: &str, seconds: f32, rate: f32, aims: bool) -> Take {
        self.after(doc, &[], moment, seconds, rate, aims)
    }

    /// The same right after other moments, each of which got half a second: blades strike to one side and then to the other.
    pub fn after(&mut self, doc: &Doc, before: &[&str], moment: &str, seconds: f32, rate: f32, aims: bool) -> Take {
        self.show.begin(doc, before.first().unwrap_or(&moment), 0.0);
        for next in before.iter().skip(1).chain(before.first().map(|_| &moment)) {
            self.show.go_on(0.5);
            self.show.again(next);
        }
        if aims {
            self.show.press("secondary");
            // Up to the eye, and then the moment from its start.
            self.show.go_on(0.5);
            self.show.again(moment);
        }
        let count = (seconds * rate).ceil() as usize;
        let mut take = Take { seconds, rate, parts: self.parts.iter().map(|p| p.0.clone()).collect(), ..Default::default() };
        for i in 0..=count {
            // The script hears of the moment in the first step, and puts everything into its place in the second.
            let long = if i == 0 { crate::world::STEP * 2.0 } else { 1.0 / rate };
            let at = i as f32 / rate;
            take.sounds.extend(self.show.go_on(long).into_iter().map(|(name, volume)| (at, name, volume)));
            take.frames.push(self.frame());
        }
        take
    }

    /// A moment of the skin, or what the weapon does without one, as long as it takes.
    pub fn moment(&mut self, doc: &Doc, moment: &str, rate: f32) -> Take {
        let long = doc.skins.get(&self.show.held.skin).map_or(2.6, |s| skin::length(&s, moment));
        self.take(doc, moment, long, rate, false)
    }

    fn frame(&self) -> Frame {
        let g = self.show.play().game();
        let w = &g.world;
        let (mut reveal, mut light) = (1.0, 0.0);
        let places = self.parts.iter().map(|(part, id, centre, full)| {
            let here = w.at(*id).zip(w.held.get(id));
            let Some((i, [_, (at, rot)])) = here else { return Place { at: Vec3::ZERO, rot: Quat::IDENTITY, size: 1.0, seen: false } };
            let o = &w.scene.objects[i];
            if part.name == "body"
                && let Some(t) = o.tint
            {
                (reveal, light) = (f32::from(t.0[0]) / 255.0, f32::from(t.0[1]) / 255.0 * 4.0);
            }
            let size = o.size[0] / full.x.max(1e-6);
            Place { at: *at - *rot * (*centre * size), rot: *rot, size, seen: o.visible }
        }).collect();
        let fingers = ["hands", "left"].map(|hand| {
            let found = self.parts.iter().find(|p| p.0.name == hand).and_then(|p| w.things[w.at(p.1)?].mover.as_deref());
            found.map_or(vec![], |m| m.rig.globals(&m.motion.pose(&m.rig, 1.0)))
        });
        Frame { places, fingers, reveal, light }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::Kept;
    use crate::save::tests::Folder;

    #[test]
    fn a_movement_can_be_written_down() {
        let f = Folder::new("motion");
        let mut doc = Doc::open(&f.0.join("project"), None).unwrap();
        let skin = skin::Skin::ready()[0].0;
        let mut r = Recorder::new(&mut doc, "rifle", skin).unwrap();
        let find = |t: &Take, n: &str| t.parts.iter().position(|p| p.name == n).unwrap();

        let rest = r.take(&doc, "", 0.1, 60.0, false);
        let (body, hand, left, magazine) = (find(&rest, "body"), find(&rest, "hands"), find(&rest, "left"), find(&rest, "magazine"));
        assert!(rest.frames.iter().all(|f| f.fingers.iter().all(|h| h.len() >= super::super::hand::BONES.len())));
        assert!(rest.frames[0].places[body].at.z < -0.1, "it is in front of the eye");

        let look = r.moment(&doc, "look", 60.0);
        assert_eq!(look.frames.len(), (look.seconds * 60.0).ceil() as usize + 1);
        let far = |t: &Take, p: usize| t.frames.iter().map(|f| f.places[p].at.distance(t.frames[0].places[p].at)).fold(0.0, f32::max);
        assert!(far(&look, body) > 0.05 && far(&look, hand) > 0.02);
        // Nothing jumps from one picture to the next.
        for p in [body, hand, left] {
            let jump = look.frames.windows(2).position(|f| f[0].places[p].at.distance(f[1].places[p].at) > 0.12);
            assert_eq!(jump.map(|i| (i, look.frames[i].places[p], look.frames[i + 1].places[p])), None, "{} jumps", look.parts[p].name);
        }
        let load = r.moment(&doc, "reload", 60.0);
        let apart = |f: &Frame| f.places[left].at.distance(f.places[magazine].at);
        assert!(load.frames.iter().any(|f| (apart(f) - apart(&load.frames[0])).abs() > 0.05));
        let aimed = r.take(&doc, "", 0.1, 60.0, true);
        assert!(aimed.frames[0].places[body].at.x.abs() < 0.01 && rest.frames[0].places[body].at.x > 0.05, "aimed, it is in the middle");
    }
}

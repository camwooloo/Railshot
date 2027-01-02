//! Whether a weapon goes through the hands that hold it. Fingers, palms and arms are bones with a thickness, and whatever comes nearer
//! to such a bone than a glove gives way is inside of the hand. It is measured in the running game, so nothing can look different there.

use super::hand::{self, BONES};
use super::show::Show;
use crate::assets::Library;
use crate::doc::Doc;
use crate::play::Play;
use glam::{Quat, Vec3};
use rapier3d::parry::{query, shape::{Segment, TriMesh}};
use rapier3d::prelude::Pose;

/// Somewhere that two things are inside of each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Seconds since the moment began.
    pub at: f32,
    pub what: String,
    /// What it is inside of: a part of the weapon, or the other hand.
    pub of: String,
    /// In centimetres.
    pub deep: f32,
}

struct Solid {
    id: u32,
    name: &'static str,
    mesh: TriMesh,
}
struct Limb {
    side: &'static str,
    hand: u32,
    arm: Option<u32>,
}

/// What of the first weapon can touch what.
pub struct Touch {
    solids: Vec<Solid>,
    limbs: Vec<Limb>,
}

/// Everything is measured in centimetres: with the tiny triangles of a weapon in metres, numbers get too small to tell apart.
const CM: f32 = 100.0;

/// A bone in the world: its name, both ends, its thickness, and how much of it may be inside of something.
struct Stick {
    name: String,
    line: Segment,
    thick: f32,
    gives: f32,
}

impl Touch {
    pub fn new(play: &Play, library: &Library) -> Option<Self> {
        let g = play.game();
        let data = g.world.scene.objects.iter().find(|o| o.script.as_deref() == Some(super::SCRIPT))?.data.get("weapons")?.get(0)?;
        let id = |p: &str| data["parts"][p]["id"].as_u64().map(|i| i as u32);
        let solids = ["body", "magazine", "action"].into_iter().filter_map(|name| {
            let id = id(name)?;
            let o = g.world.scene.objects.iter().find(|o| o.id == id)?;
            let m = &library.models[library.find(o.model.as_deref()?)?].1;
            let points = m.mesh.vertices.iter().map(|v| Vec3::from(v.pos) * m.size * CM).collect();
            Some(Solid { id, name, mesh: TriMesh::new(points, m.mesh.indices.as_chunks::<3>().0.to_vec()).ok()? })
        }).collect();
        let limbs = [("right", "hands", "arm"), ("left", "left", "left-arm")].into_iter().filter_map(|(side, h, a)| Some(Limb { side, hand: id(h)?, arm: id(a) })).collect();
        Some(Self { solids, limbs })
    }

    /// Where the bones of a hand are in the world. None while it can't be seen.
    fn sticks(&self, play: &Play, limb: &Limb) -> Option<Vec<Stick>> {
        let w = &play.game().world;
        let i = w.at(limb.hand).filter(|i| w.scene.objects[*i].visible)?;
        let m = w.things[i].mover.as_deref()?;
        let (at, rot) = w.things[i].new;
        let bones = m.rig.globals(&m.motion.pose(&m.rig, 1.0));
        let sign = if limb.side == "right" { 1.0 } else { -1.0 };
        let mut all: Vec<Stick> = hand::bones(sign).map(|(bone, a, b, r)| {
            let place = |v: Vec3| (at + rot * bones[bone].transform_point3(v)) * CM;
            let line = Segment::new(place(a), place(b));
            Stick { name: if bone == 0 { format!("{} palm", limb.side) } else { format!("{} {}", limb.side, BONES[bone]) }, line, thick: r, gives: if bone == 0 { 0.7 } else { 0.35 } }
        }).collect();
        if let Some(a) = limb.arm.and_then(|a| w.at(a)) {
            // The wrist is the origin of an arm, and its front.
            let o = &w.scene.objects[a];
            let (at, rot) = w.things[a].new;
            let (at, front) = (at * CM, o.scale().z * 50.0 - 0.9);
            for (from, to, r) in [(3.0, 9.0, 2.7), (9.0, 30.0, 3.4)] {
                all.push(Stick { name: format!("{} arm", limb.side), line: Segment::new(at + rot * Vec3::Z * (front - from), at + rot * Vec3::Z * (front - to)), thick: r, gives: 0.4 });
            }
        }
        Some(all)
    }

    /// Everything that is inside of something else right now.
    pub fn now(&self, play: &Play, time: f32) -> Vec<Hit> {
        let w = &play.game().world;
        let hands: Vec<(&Limb, Vec<Stick>)> = self.limbs.iter().filter_map(|l| Some((l, self.sticks(play, l)?))).collect();
        let mut out: Vec<Hit> = vec![];
        let mut add = |what: &str, of: &str, deep: f32| match out.iter_mut().find(|h| h.what == what && h.of == of) {
            Some(h) => h.deep = h.deep.max(deep),
            None => out.push(Hit { at: time, what: what.into(), of: of.into(), deep }),
        };
        for s in &self.solids {
            let Some(i) = w.at(s.id) else { continue };
            let (at, rot): (Vec3, Quat) = w.things[i].new;
            // A magazine that is hidden for a moment is made tiny.
            if w.scene.objects[i].size[0] * CM < s.mesh.local_aabb().extents().x * 0.5 {
                continue;
            }
            for b in hands.iter().flat_map(|h| &h.1) {
                let near = query::distance(&Pose::from_parts(at * CM, rot), &s.mesh, &Pose::IDENTITY, &b.line).map_or(99.0, |d| d.distance);
                if b.thick - near > b.gives {
                    add(&b.name, s.name, b.thick - near);
                }
            }
        }
        if let [(_, a), (_, b)] = &hands[..] {
            for p in a {
                for q in b {
                    let near = query::distance(&Pose::IDENTITY, &p.line, &Pose::IDENTITY, &q.line).map_or(99.0, |d| d.distance);
                    let deep = p.thick + q.thick - near;
                    if deep > 0.6 {
                        add(&p.name, &q.name, deep);
                    }
                }
            }
        }
        out
    }
}

/// Goes through a whole moment of a show and tells where hands and weapon are inside of each other: the deepest place of each pair,
/// with the time from when until when.
pub fn look(doc: &Doc, show: &mut Show, moment: &str, seconds: f32) -> Vec<(Hit, f32)> {
    show.begin(doc, moment, 0.0);
    let Some(t) = Touch::new(show.play(), &doc.library) else { return vec![] };
    let mut all: Vec<(Hit, f32, f32)> = vec![];
    for i in 1..=(seconds * 60.0) as usize {
        show.go_on(1.0 / 60.0);
        let time = i as f32 / 60.0;
        for h in t.now(show.play(), time) {
            match all.iter_mut().rev().find(|(o, _, end)| o.what == h.what && o.of == h.of && time - end < 0.1) {
                Some((o, _, end)) => {
                    *end = time;
                    if h.deep > o.deep {
                        *o = h;
                    }
                }
                None => all.push((h, time, time)),
            }
        }
    }
    all.into_iter().map(|(h, from, to)| (Hit { at: from, ..h }, to)).collect()
}

/// The same in words. A fingertip that brushes past while a hand opens or closes, for three pictures of a sixtieth of a second at most,
/// is nothing that anybody can see.
pub fn told(all: &[(Hit, f32)]) -> Vec<String> {
    let brief = |h: &Hit, to: f32| to - h.at < 0.04 && !h.what.ends_with("palm") && !h.what.ends_with("arm");
    all.iter().filter(|(h, to)| !brief(h, *to)).map(|(h, to)| format!("from {:.2} to {to:.2} s the {} is up to {:.1} cm inside of the {}", h.at, h.what, h.deep, h.of)).collect()
}

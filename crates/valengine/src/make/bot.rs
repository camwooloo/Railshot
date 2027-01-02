//! Writes the bots: their skeleton with all its movements, what they hold, and the bodies they can have.
use super::Writer;
use super::weapon::{Heard, Shape, bone, heard, paints, shape};
use crate::assets::materials::{Material, Texture};
use crate::bots::agents;
use crate::bots::draw::VERSION;
use crate::bots::pose::{Additive, BotClip, Hitbox};
use crate::skeleton::Bone;

/// Gain by distance: this many points, one each 250 units.
pub const POINTS: usize = 41;

/// A weapon in the hands of a bot, which lies in the bone R_WeaponPoint. Its bones are Root and what moves, with Muzzle at its end.
#[derive(Clone, Debug)]
pub struct Held {
    pub name: String,
    pub shape: Shape,
    pub reload: Option<BotClip>,
    pub shot: Option<BotClip>,
    pub sound: Heard,
    pub far: [f32; POINTS],
}

#[derive(Clone, Debug, Default)]
pub struct BotFile {
    pub textures: Vec<Texture>,
    pub materials: Vec<Material>,
    /// Of those whose own body isn't there yet.
    pub body: Shape,
    /// One for each of `BotGun::all`.
    pub guns: Vec<Held>,
    /// The bones that all bodies copy, by their names.
    pub bones: Vec<(String, i32, Bone)>,
    pub boxes: Vec<Hitbox>,
    /// A movement and all its names. Both bodies of the file move alike, by the first one.
    pub clips: Vec<(Vec<String>, BotClip)>,
    /// A hit, one of the head, and a kill.
    pub sounds: Vec<Heard>,
}

fn clip(o: &mut Writer, c: &BotClip, bodies: usize) {
    o.one(match c.additive {
        Additive::No => 0i32,
        Additive::InModel => 1,
        Additive::InBone => 2,
    });
    let frames = &c.frames[0];
    o.one(c.dur).int(frames.len()).list(&c.bones);
    for _ in 0..bodies {
        frames.iter().flatten().for_each(|b| bone(o, b));
    }
}

pub fn write_bots(f: &BotFile) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(VERSION);
    paints(&mut o, &f.textures, &f.materials);
    shape(&mut o, &f.body);
    o.int(f.guns.len());
    for g in &f.guns {
        o.text(&g.name);
        shape(&mut o, &g.shape);
        // the magazine and everything else is part of it
        o.flag(false).int(0);
        for c in [&g.reload, &g.shot] {
            o.flag(c.is_some());
            if let Some(c) = c {
                clip(&mut o, c, 1);
            }
        }
        // no part of the reload repeats, and nothing makes it quiet
        o.many(&[0.0f32; 2]).flag(false);
    }
    o.int(f.bones.len());
    for (name, parent, _) in &f.bones {
        o.text(name).one(*parent);
    }
    for _ in 0..2 {
        f.bones.iter().for_each(|(_, _, b)| bone(&mut o, b));
    }
    o.int(f.boxes.len());
    for b in &f.boxes {
        o.int(b.bone).int(b.region as usize);
        o.one(b.a).one(b.b).one(b.radius);
    }
    o.int(f.clips.len());
    f.clips.iter().for_each(|(_, c)| clip(&mut o, c, 2));
    o.int(f.clips.iter().map(|c| c.0.len()).sum());
    for (k, (names, _)) in f.clips.iter().enumerate() {
        names.iter().for_each(|n| _ = o.text(n).int(k));
    }
    o.int(f.sounds.len());
    f.sounds.iter().for_each(|s| heard(&mut o, s));
    for g in &f.guns {
        o.int(1);
        heard(&mut o, &g.sound);
        o.many(&g.far);
    }
    o.0
}

/// One body that bots can have: its bones copy those of the same names.
pub fn write_agent(textures: &[Texture], materials: &[Material], body: &Shape) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(agents::VERSION);
    paints(&mut o, textures, materials);
    shape(&mut o, body);
    // the first of the two skeletons, and no portrait
    o.int(0).one(-1i32);
    // and nothing that glows or flies around it
    (0..6).for_each(|_| _ = o.int(0));
    o.0
}

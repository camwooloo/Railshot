//! Writes weapons: the file of a common one, with its arms, and those of its skins. There are no effects in them, so the muzzle gets the
//! flash of the program itself.
use super::Writer;
use super::map::write_materials;
use crate::assets::materials::{Material, Texture};
use crate::maps::file::Section;
use crate::math::{Vec3, vec3};
use crate::render::living::{Glow, MARK, Numbers};
use crate::skeleton::{Bone, IDENTITY, Matrix, quat, rigid_inverse, times};

/// A corner that goes along with up to four bones, by parts that make 1 together.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub p: Vec3,
    pub n: Vec3,
    pub uv: [f32; 2],
    pub bones: [u8; 4],
    pub parts: [f32; 4],
}

/// All of a corner belongs to one bone.
pub const WHOLE: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

/// Something with bones. Each comes after its parent.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub bones: Vec<(String, i32, Bone)>,
    /// In the space of the model, with the bones as they stand in `bones`.
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub sections: Vec<Section>,
    /// For surfaces that live: as many as there are corners, or none.
    pub worn: Vec<Worn>,
}

/// What a surface that lives wants to know of a corner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Worn {
    /// Where it is on the thing itself: to its left, up and ahead, in metres.
    pub place: [f32; 3],
    /// A direction that all faces of the corner share, for lines around it.
    pub shared: [f32; 3],
    /// Its paint.
    pub code: u32,
}

/// The surfaces that live, see `render::living`.
#[derive(Clone, Debug, Default)]
pub struct Lives {
    pub numbers: Vec<Numbers>,
    /// Of each material: which numbers, -1 for none, and 1 for ink.
    pub of: Vec<[i32; 2]>,
    /// By action.
    pub glows: Vec<(String, Glow)>,
}

/// One action of the arms (0) or of the weapon (1).
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub of: i32,
    /// Blends in and out, in seconds.
    pub enters: f32,
    pub exits: f32,
    /// When to hear which sound.
    pub sounds: Vec<(f32, usize)>,
    /// When a casing flies out.
    pub casings: Vec<f32>,
    /// It is laid over what else moves, each bone in its own space.
    pub added: bool,
    pub seconds: f32,
    pub frames: Vec<Vec<Bone>>,
}

/// What is looked through: where its middle is on the weapon, and the picture of a scope.
#[derive(Clone, Debug)]
pub struct Sight {
    pub bone: String,
    /// Around that middle, as it is in front of the eye: ahead, right and up.
    pub scope: Option<Shape>,
}

/// Its samples are 48,000 a second, for two ears.
#[derive(Clone, Debug)]
pub struct Heard {
    pub name: String,
    pub gain: f32,
    /// One of them is rolled each time.
    pub versions: Vec<Vec<i16>>,
}

#[derive(Clone, Debug, Default)]
pub struct WeaponFile {
    pub textures: Vec<Texture>,
    pub materials: Vec<Material>,
    /// Only the common weapon has them.
    pub arms: Option<Shape>,
    pub weapon: Shape,
    pub sights: Vec<Sight>,
    /// What flies out at a bone, and the way it does.
    pub casing: Option<(String, Vec3, Shape)>,
    pub clips: Vec<Clip>,
    pub sounds: Vec<Heard>,
    pub shot: Option<usize>,
    /// The numbers of the common weapon, by the names of `assets::names`.
    pub numbers: Vec<(String, Vec<f32>)>,
    /// Skins: bones that turn around their Z axis by themselves, in degrees a second.
    pub spins: Vec<(String, f32)>,
    pub lives: Option<Lives>,
    /// A skin of a knife.
    pub blade: bool,
}

pub const STILL: Bone = Bone {
    r: quat(0.0, 0.0, 0.0, 1.0),
    t: vec3(0.0, 0.0, 0.0),
    s: vec3(1.0, 1.0, 1.0),
};

pub(super) fn bone(o: &mut Writer, b: &Bone) {
    o.many(&[b.r.x, b.r.y, b.r.z, b.r.w]).one(b.t).one(b.s);
}

pub(super) fn shape(o: &mut Writer, s: &Shape) {
    o.int(s.bones.len());
    let mut all: Vec<Matrix> = Vec::new();
    for (name, parent, b) in &s.bones {
        let above = usize::try_from(*parent).map_or(IDENTITY, |p| all[p]);
        let m = times(&b.matrix(), &above);
        o.text(name).one(*parent);
        bone(o, b);
        o.one(rigid_inverse(&m));
        all.push(m);
    }
    // nobody sees it, but every model has to have something
    let nothing = s.indices.is_empty();
    let none = Corner {
        p: vec3(0.0, 0.0, 0.0),
        n: vec3(0.0, 0.0, 1.0),
        uv: [0.0; 2],
        bones: [0; 4],
        parts: WHOLE,
    };
    let one = ([none], [0u32; 3]);
    let (corners, indices): (&[Corner], &[u32]) = if nothing {
        (&one.0, &one.1)
    } else {
        (&s.corners, &s.indices)
    };
    o.int(corners.len()).int(indices.len());
    o.int(s.sections.len());
    for c in corners {
        o.one(c.p).one(c.n).many(&c.uv);
        o.many(&c.bones).many(&c.parts);
    }
    for (k, c) in corners.iter().enumerate() {
        // what only the materials of the other game ask for
        o.many(&[0.0f32; 3]).one(c.n).one(1.0f32).many(&c.uv);
        match s.worn.get(k) {
            Some(w) => o.many(&w.place).many(&w.shared).one(w.code),
            None => o.many(&[0.0f32; 6]).many(&[255u8; 4]),
        };
    }
    o.many(indices).many(&s.sections);
}

fn clip(o: &mut Writer, c: &Clip) {
    o.text(&c.name).one(c.of).many(&[c.enters, c.exits]);
    o.int(0);
    o.int(c.casings.len());
    for t in &c.casings {
        o.one(*t).many(&[1i32, 1, 0]);
    }
    o.int(c.sounds.len());
    for (t, which) in &c.sounds {
        o.one(*t).int(*which);
    }
    o.one(-1.0f32).one(if c.added { 2i32 } else { 0 });
    o.one(c.seconds).int(c.frames.len());
    c.frames.iter().flatten().for_each(|b| bone(o, b));
}

fn sight(o: &mut Writer, s: &Sight) {
    let bones = ["Root", "ScopeTarget"];
    let bones = bones.iter().enumerate();
    let empty = Shape {
        bones: bones
            .map(|(k, n)| ((*n).into(), k as i32 - 1, STILL))
            .collect(),
        ..Default::default()
    };
    o.int(0).text(&s.bone).one(1.0f32);
    shape(o, &empty);
    for _ in 0..3 {
        o.int(0).one(0.0f32);
    }
    o.flag(s.scope.is_some());
    if let Some(s) = &s.scope {
        shape(o, s);
    }
    // no lines of their own: they are part of the scope
    o.int(0);
}

pub(super) fn heard(o: &mut Writer, s: &Heard) {
    o.text(&s.name).int(1).many(&[s.gain, 0.0, 0.0, 0.0]);
    o.int(s.versions.len());
    for v in &s.versions {
        o.int(2).int(48_000).list(v);
    }
}

/// Materials without programs of their own.
pub(super) fn paints(o: &mut Writer, textures: &[Texture], materials: &[Material]) {
    write_materials(o, textures, materials);
    o.int(materials.len());
    for _ in materials {
        o.int(0);
    }
}

/// The file of a common weapon, which has arms, or of a skin.
pub fn write_weapon(w: &WeaponFile) -> Vec<u8> {
    let mut o = Writer::default();
    let skin = w.arms.is_none();
    o.many(if skin { b"TRAt" } else { b"TRAm" });
    paints(&mut o, &w.textures, &w.materials);
    // no portrait, or no reflection
    o.one(if skin { -1i32 } else { 0 });
    o.flag(!skin);
    if let Some(a) = &w.arms {
        shape(&mut o, a);
    }
    shape(&mut o, &w.weapon);
    o.int(0);
    o.int(w.sights.len());
    w.sights.iter().for_each(|s| sight(&mut o, s));
    // no second magazine and no bullets to see
    o.int(0).int(0).text("").int(0).int(0).int(0).int(0);
    o.flag(w.casing.is_some());
    if let Some((bone, way, model)) = &w.casing {
        o.text(bone).many(&[130.0f32, 210.0]).one(*way);
        o.many(&[18.0f32, 14.0, 0.0, 0.9, 0.0]).int(1);
        shape(&mut o, model);
    }
    // no magazine that falls; a casing with every shot, unless the clips say when
    let by_shot = w.casing.is_some() && w.clips.iter().all(|c| c.casings.is_empty());
    o.int(0);
    (0..3).for_each(|_| _ = o.flag(by_shot));
    // what spins belongs to the layer of a skin, which moves nothing else
    let layer = if w.spins.is_empty() {
        0
    } else {
        w.weapon.bones.len()
    };
    o.list(&vec![0.0f32; layer]);
    // effects: no places, models, systems or beginnings of them, nothing replaced, and nothing that glows
    (0..6).for_each(|_| _ = o.int(0));
    if skin {
        // one look, which nobody rolls
        o.int(1).int(0).int(0);
    }
    o.int(w.clips.len());
    w.clips.iter().for_each(|c| clip(&mut o, c));
    let shot = w.shot.map_or(-1, |s| s as i32);
    o.many(&[shot, shot, -1]);
    // by kills, by effects, by states, and the voice
    (0..4).for_each(|_| _ = o.int(0));
    o.int(w.sounds.len());
    w.sounds.iter().for_each(|s| heard(&mut o, s));
    if skin {
        // nothing joined, loose or added
        o.int(0).int(w.spins.len());
        for (bone, speed) in &w.spins {
            o.text(bone).one(*speed);
            o.many(&[1.0f32, 1.0, 0.0, 1.0, 0.0, 1.0]);
        }
        o.int(0).int(0);
        if w.blade {
            // three swings that take turns, no other weapons, and no second form
            o.int(3);
            (0..4).for_each(|_| _ = o.int(0));
        }
        if let Some(l) = &w.lives {
            o.many(MARK).list(&l.numbers).list(&l.of);
            o.int(l.glows.len());
            for (action, g) in &l.glows {
                o.text(action).list(&g.light).list(&g.reveal);
            }
        }
    } else {
        o.int(w.numbers.len());
        for (name, all) in &w.numbers {
            o.text(name).list(all);
        }
    }
    o.0
}

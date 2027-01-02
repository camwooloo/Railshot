//! Bodies that were sculpted in Blender: a light model of the right half, whose depth, creases and wear were baked into three pictures.
//! `tools/sculpt` makes them. The colours come from the paints of the skin, so that one sculpt can be worn in many ways.
//! tint: the colour over that of the paint, by 2. fine: which way the surface looks (ahead, up, right) and how dull it is.
//! marks: worn to the metal, inlaid with the accent, glowing, and how open to light it is.

use super::{Part, body::Fit};
use crate::living::Coat;
use crate::mesh::Vertex;
use crate::scene::Rgb;
use crate::surface::Surface;
use glam::{Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

pub const FOLDER: &str = "sculpts";
pub const FILES: [&str; 4] = ["shape.glb", "tint.webp", "fine.webp", "marks.webp"];
macro_rules! ready {
    ($name:literal) => { ($name, [
        include_bytes!(concat!("sculpts/", $name, "/shape.glb")), include_bytes!(concat!("sculpts/", $name, "/tint.webp")),
        include_bytes!(concat!("sculpts/", $name, "/fine.webp")), include_bytes!(concat!("sculpts/", $name, "/marks.webp")),
    ]) };
}
/// One for skins that are drawn in ink, which take no pictures.
macro_rules! drawn {
    ($name:literal) => { ($name, [include_bytes!(concat!("sculpts/", $name, "/shape.glb")), &[], &[], &[]]) };
}
type Files = [&'static [u8]; 4];
#[rustfmt::skip]
pub static READY: [(&str, Files); 32] = [
    ready!("field-pistol"), ready!("field-heavy-pistol"), ready!("field-machine-pistol"), ready!("field-smg"),
    ready!("field-shotgun"), ready!("field-carbine"), ready!("field-rifle"), ready!("field-marksman-rifle"),
    ready!("field-sniper-rifle"), ready!("field-machine-gun"), ready!("field-knife"),
    ready!("night-orrery-rifle"), ready!("night-orrery-pistol"), ready!("night-orrery-knife"),
    ready!("ember-vein-rifle"), ready!("ember-vein-pistol"), ready!("ember-vein-knife"),
    ready!("paper-crane-rifle"), ready!("paper-crane-pistol"), ready!("paper-crane-knife"),
    ready!("frost-bloom-rifle"), ready!("frost-bloom-pistol"), ready!("frost-bloom-knife"),
    ready!("jade-serpent-rifle"), ready!("jade-serpent-pistol"), ready!("jade-serpent-knife"),
    ready!("storm-coil-rifle"), ready!("storm-coil-pistol"), ready!("storm-coil-knife"),
    drawn!("first-print-rifle"), drawn!("first-print-pistol"), drawn!("first-print-knife"),
];
/// The name of the sculpt that a weapon has without a skin.
pub fn plain(arm: &str) -> Option<String> {
    READY.iter().map(|r| r.0).find(|n| n.strip_prefix("field-") == Some(arm)).map(str::to_string)
}
/// What a corner is made of, after the six paints: leather, which keeps its own colour.
const LEATHER: u32 = 6;
/// Its usual colour.
pub const HIDE: Rgb = Rgb::hex(0x46302d);
const MOST: usize = 60_000;

type Picture = Arc<image::RgbaImage>;
struct Corner {
    pos: Vec3,
    normal: Vec3,
    uv: Vec2,
    slot: u32,
}
pub struct Sculpt {
    /// Corners in centimetres on the bench, three for each triangle.
    parts: Vec<(Part, Vec<Corner>, Vec<u32>)>,
    /// Nothing in one that is only for skins drawn in ink.
    pictures: Option<[Picture; 3]>,
}

/// The ready one or the project's own of this name. What was read once stays, as all parts of a weapon share their pictures.
pub fn load(root: &Path, name: &str) -> Result<Arc<Sculpt>, String> {
    type Kept = (Option<std::time::SystemTime>, Arc<Sculpt>);
    static ALL: OnceLock<Mutex<HashMap<std::path::PathBuf, Kept>>> = OnceLock::new();
    let folder = root.join(FOLDER).join(crate::assets::plain_name(name)?);
    let time = std::fs::metadata(folder.join(FILES[0])).and_then(|m| m.modified()).ok();
    let key = if time.is_some() { folder.clone() } else { name.into() };
    let all = ALL.get_or_init(Default::default);
    if let Some((t, s)) = all.lock().unwrap_or_else(|e| e.into_inner()).get(&key) && *t == time {
        return Ok(s.clone());
    }
    let made = if time.is_some() {
        // Without any pictures it is one for skins that are drawn in ink.
        let bare = !FILES[1..].iter().any(|f| folder.join(f).exists());
        let own: Vec<Vec<u8>> = FILES.iter().enumerate().map(|(i, f)| if bare && i > 0 { Ok(vec![]) } else { std::fs::read(folder.join(f)).map_err(|e| format!("{FOLDER}/{name}/{f}: {e}")) }).collect::<Result<_, _>>()?;
        Sculpt::read([&own[0], &own[1], &own[2], &own[3]])
    } else {
        let ready = READY.iter().find(|r| r.0 == name).ok_or_else(|| format!("there is no sculpt called '{name}'. There are: {}", READY.map(|r| r.0).join(", ")))?;
        Sculpt::read(ready.1)
    };
    let made = Arc::new(made.map_err(|e| format!("the sculpt '{name}': {e}"))?);
    let mut all = all.lock().unwrap_or_else(|e| e.into_inner());
    // Nobody works with many at once, and their pictures are large.
    if all.len() > 6 {
        all.retain(|_, k| Arc::strong_count(&k.1) > 1 || k.1.pictures.as_ref().is_some_and(|p| Arc::strong_count(&p[0]) > 1));
    }
    all.insert(key, (time, made.clone()));
    Ok(made)
}

impl Sculpt {
    fn read(files: [&[u8]; 4]) -> Result<Self, String> {
        let gltf::Gltf { document, blob } = crate::kit::packed::open(files[0])?;
        let blob = blob.ok_or("there are no shapes in it")?;
        let mut parts = vec![];
        for node in document.nodes() {
            let part = match node.name().unwrap_or_default() { "magazine" => Part::Magazine, "action" => Part::Action, _ => Part::Body };
            let Some(mesh) = node.mesh() else { continue };
            let (mut corners, mut order) = (vec![], vec![]);
            for p in mesh.primitives() {
                let name = p.material().name().unwrap_or_default().trim_start_matches("slot-").split('.').next().unwrap_or_default().to_string();
                let slot = crate::living::PAINTS.iter().position(|q| q.0 == name).map_or(LEATHER, |i| i as u32);
                let r = p.reader(|b| (b.index() == 0).then_some(&blob[..]));
                let (Some(pos), Some(normal), Some(uv), Some(list)) = (r.read_positions(), r.read_normals(), r.read_tex_coords(0), r.read_indices()) else { return Err("corners, directions or places on the picture are missing".into()) };
                let first = corners.len() as u32;
                corners.extend(pos.zip(normal).zip(uv.into_f32()).map(|((p, n), uv)| Corner { pos: p.into(), normal: n.into(), uv: uv.into(), slot }));
                let count = corners.len() as u32 - first;
                for i in list.into_u32() {
                    if i >= count { return Err("it is damaged".into()); }
                    order.push(first + i);
                }
            }
            if corners.iter().any(|c: &Corner| !(c.pos.is_finite() && c.normal.is_finite() && c.uv.is_finite()) || c.pos.length() > 300.0) {
                return Err("it must be in centimetres, with every place a number".into());
            }
            parts.push((part, corners, order));
        }
        if parts.iter().map(|p| p.2.len() * 2 / 3).sum::<usize>() > MOST {
            return Err(format!("it has more than {MOST} triangles with both halves"));
        }
        if files[1..].iter().all(|f| f.is_empty()) {
            return Ok(Self { parts, pictures: None });
        }
        let picture = |bytes: &[u8]| image::load_from_memory(bytes).map_err(|e| e.to_string());
        let [tint, fine, marks] = std::thread::scope(|s| [1, 2, 3].map(|i| s.spawn(move || picture(files[i]))).map(|t| t.join().unwrap_or_else(|_| Err("its pictures can't be read".into()))));
        let (tint, fine, marks) = (tint?.into_rgba8(), fine?, marks?);
        let w = tint.width();
        if !w.is_power_of_two() || !(2..=4096).contains(&w) || tint.height() != w {
            return Err("its pictures must be square, all of the same size, up to 4096 wide, and a power of two".into());
        }
        let size = |p: &image::DynamicImage| (p.width(), p.height());
        let (fine, marks) = match (size(&fine), size(&marks)) {
            (f, m) if f == (w, w) && m == (w, w) => (fine.into_rgba8(), marks.into_rgba8()),
            (f, m) if f == (w, w * 2) && m == (w, w * 9 / 2) => together(fine, marks)?,
            _ => return Err("its pictures differ in size".into()),
        };
        let pictures = [tint, fine, marks].map(Arc::new);
        Ok(Self { parts, pictures: Some(pictures) })
    }
}

/// The ways a surface looks with how dull it is, and its marks with how open it is to light, from the grey pictures that `tools/sculpt/small.py` writes.
fn together(ways: image::DynamicImage, rest: image::DynamicImage) -> Result<(image::RgbaImage, image::RgbaImage), String> {
    let grey = |p: image::DynamicImage| {
        let p = p.into_rgb8();
        image::GrayImage::from_raw(p.width(), p.height(), p.as_raw().chunks_exact(3).map(|c| c[1]).collect())
    };
    let damaged = || "its pictures are damaged".to_string();
    let (ways, rest) = (grey(ways).ok_or_else(damaged)?, grey(rest).ok_or_else(damaged)?);
    let w = ways.width();
    let n = (w * w) as usize;
    let (ahead, up) = ways.as_raw().split_at(n);
    let [dull, worn, inlaid, glows] = [0, 1, 2, 3].map(|k| &rest.as_raw()[k * n..][..n]);
    let fine = || {
        let right = crate::kit::packed::wide(&rest, 0, w * 4);
        let of = |v: u8| f32::from(v) / 127.5 - 1.0;
        let mut out = Vec::with_capacity(n * 4);
        for i in 0..n {
            let (x, y, soft) = (of(ahead[i]), of(up[i]), of(right[i]));
            // Exact where the surface looks clearly to a side. Close to the edge a little less ahead or up would be a lot to the side.
            let left = 1.0 - x * x - y * y;
            let z = if left > 0.15 && soft.abs() > 0.15 { left.sqrt().copysign(soft) } else { soft };
            out.extend([ahead[i], up[i], (z * 127.5 + 128.0).clamp(0.0, 255.0) as u8, dull[i]]);
        }
        image::RgbaImage::from_raw(w, w, out)
    };
    let marks = || {
        let open = crate::kit::packed::wide(&rest, w / 2, w * 4);
        image::RgbaImage::from_raw(w, w, (0..n).flat_map(|i| [worn[i], inlaid[i], glows[i], open[i]]).collect())
    };
    let (fine, marks) = std::thread::scope(|s| {
        let fine = s.spawn(fine);
        let marks = marks();
        (fine.join().ok().flatten(), marks)
    });
    Ok((fine.ok_or_else(damaged)?, marks.ok_or_else(damaged)?))
}

/// The parts of a sculpt that one model needs, stretched to fit its weapon. In metres, as models are.
pub struct Net {
    sculpt: Arc<Sculpt>,
    corners: Vec<(Vec3, Vec3, Vec2, u32)>,
    order: Vec<u32>,
}
impl Net {
    /// `sight` is how much higher one looks through on this weapon than on the one that it was drawn for.
    pub fn new(sculpt: Arc<Sculpt>, fit: &Fit, sight: f32, want: impl Fn(Part) -> bool) -> Self {
        let (mut corners, mut order) = (vec![], vec![]);
        for (_, list, all) in sculpt.parts.iter().filter(|p| want(p.0)) {
            for side in [1.0, -1.0] {
                let first = corners.len() as u32;
                corners.extend(list.iter().map(|c| {
                    let mut p = fit.at(vec2(c.pos.x, c.pos.y));
                    p.y += sight * ((c.pos.y - 11.5) / 0.7).clamp(0.0, 1.0);
                    p *= 0.01;
                    (vec3(-c.pos.z * 0.01 * side, p.y, p.x), vec3(-c.normal.z * side, c.normal.y, c.normal.x), c.uv, c.slot)
                }));
                order.extend(all.chunks_exact(3).flat_map(|t| if side > 0.0 { [t[0], t[1], t[2]] } else { [t[2], t[1], t[0]] }).map(|i| first + i));
            }
        }
        Self { sculpt, corners, order }
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn places(&self) -> Vec<Vec3> {
        self.corners.iter().map(|c| c.0).collect()
    }
    /// Add it to a finished model that wears the coat already. Without a reach, `ink::wear` draws all of it afterwards, and no pictures are needed.
    pub fn join(self, model: &mut crate::assets::Model, coat: &Arc<Coat>, leather: Rgb, reach: Option<[f32; 4]>) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        let pictures = match reach {
            Some(_) => Some(self.sculpt.pictures.clone().ok_or("this body was sculpted without pictures, which is only for skins with 'drawn'")?),
            None => None,
        };
        let (first, from) = (model.mesh.vertices.len() as u32, model.mesh.indices.len() as u32);
        let code = |slot: u32| if slot == LEATHER { crate::living::mark(crate::assets::part_code(crate::scene::Material::Polymer, Some(leather)), LEATHER) } else { coat.code(slot as usize) };
        let codes: Vec<u32> = (0..=LEATHER).map(code).collect();
        model.mesh.vertices.extend(self.corners.iter().map(|(p, n, uv, slot)| Vertex {
            pos: ((*p - model.centre) / model.size).to_array(),
            normal: (*n * model.size).normalize_or(Vec3::Y).to_array(),
            tangent: (n.any_orthonormal_vector() / model.size).normalize_or(Vec3::X).to_array(),
            uv: if reach.is_some() { *uv } else { flat(*p, *n, model.size) }.to_array(),
            part: codes[*slot as usize],
        }));
        let count = self.order.len() as u32;
        model.mesh.indices.extend(self.order.iter().map(|i| first + i));
        let (Some(reach), Some([tint, fine, marks])) = (reach, pictures) else { return Ok(()) };
        if from == 0 {
            model.surfaces.clear();
            model.mesh.groups.clear();
        }
        model.mesh.groups.push((from..from + count, model.surfaces.len()));
        let living = crate::living::Living::on(model.centre, coat, reach).sculpted();
        model.surfaces.push(Surface { color: Some(tint), fine: Some(fine), extra: Some(marks), living: Some(Arc::new(living)), ..Default::default() });
        Ok(())
    }
}
/// Where a corner lies on a picture of ink, seen along the axis that it faces most. In the lengths of its own directions, as the faces of other shapes have it.
fn flat(p: Vec3, n: Vec3, size: Vec3) -> Vec2 {
    let at = if n.x.abs() > 0.5 { vec2(p.z, p.y) } else if n.y.abs() > 0.6 { vec2(p.z, p.x) } else { vec2(p.x, p.y) };
    let (m, t) = ((n * size).normalize_or(Vec3::Y), (n.any_orthonormal_vector() / size).normalize_or(Vec3::X));
    at / vec2((t * size).length(), (m.cross(t) * size).length()).max(Vec2::splat(1e-6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_sculpts_have_every_part_and_take_the_colours_of_a_skin() {
        let none = Path::new("none");
        for (name, _) in READY {
            let s = load(none, name).unwrap();
            assert!(s.parts.iter().any(|p| p.0 == Part::Body) && (name.ends_with("knife") || s.parts.iter().any(|p| p.0 == Part::Magazine)), "{name}");
            assert!(s.parts.iter().flat_map(|p| &p.1).all(|c| (0.0..=1.0).contains(&c.uv.x) && (0.0..=1.0).contains(&c.uv.y)), "{name}");
        }
        let m = crate::arms::make("arms/rifle/night-orrery", none).unwrap();
        let s = m.surfaces.last().unwrap();
        assert!(s.fine.is_some() && s.extra.is_some() && s.living.is_some());
        // Both halves, and nothing outside of the box that the engine sees.
        assert!(m.mesh.vertices.iter().all(|v| v.pos.iter().all(|p| p.abs() <= 0.501)));
        assert!(load(none, "nothing").err().unwrap().contains("night-orrery-rifle"));
        assert!(load(none, "../secret").is_err());
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = READY[0].1;
        assert!(Sculpt::read([good[0], &[], &[], &[]]).is_ok_and(|s| s.pictures.is_none()));
        for i in 0..4 {
            let mut all = good;
            all[i] = &good[i][..good[i].len() / 3];
            assert!(Sculpt::read(all).is_err(), "{}", FILES[i]);
        }
    }
}

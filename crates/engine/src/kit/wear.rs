//! Clothes with real folds: sewn and hung over the engine's own body in Blender by the scripts in `tools/blender`, and shipped inside the engine.
//!
//! A piece is a GLB file in `wear/`: in metres, Y up, looking towards +Z, on the body of `anime.rs` before it gets its height and build,
//! with its bones by name. Beside it is a picture of masks: red where a pen draws a line, green how much light reaches into a fold,
//! blue the details in a second colour. What is see-through in it has a third one. So every piece takes any colour.

use super::brush::{Canvas, smooth};
use glam::*;
use std::borrow::Cow;

/// A piece of clothing and its masks.
pub struct Wear {
    shape: Cow<'static, [u8]>,
    masks: Cow<'static, [u8]>,
}
macro_rules! wear {
    ($name:literal) => { wear!($name, $name) };
    ($name:literal, $masks:literal) => {
        Wear { shape: Cow::Borrowed(include_bytes!(concat!("wear/", $name, ".glb"))), masks: Cow::Borrowed(include_bytes!(concat!("wear/", $masks, ".png"))) }
    };
}
pub static TEE: Wear = wear!("street-tee");
pub static TROUSERS: Wear = wear!("street-trousers");
/// The left one.
pub static SHOE: Wear = wear!("street-shoe");
/// Gear that is worn over the clothes shares one picture: cloth in its upper half, hard plates in its lower one.
pub static VEST: Wear = wear!("gear-vest", "gear");
/// For the left knee.
pub static KNEE: Wear = wear!("gear-knee", "gear");
pub static HELMET: Wear = wear!("gear-helmet", "gear");

/// Everything of a piece that is made of one material.
pub struct Body {
    pub material: String,
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    /// Names of the bones, which `who` counts.
    pub bones: Vec<String>,
    pub who: Vec<Vec<(usize, f32)>>,
    pub indices: Vec<u32>,
}

impl Wear {
    /// A piece of somebody's own, see `clothes.rs`.
    pub fn own(shape: Vec<u8>, masks: Vec<u8>) -> Self {
        Self { shape: Cow::Owned(shape), masks: Cow::Owned(masks) }
    }
    pub fn read(&self) -> Result<Vec<Body>, String> {
        let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&self.shape).map_err(|e| format!("a piece of clothing can't be read: {e}"))?;
        let blob = blob.ok_or("a piece of clothing has no shapes in it")?;
        let bones: Vec<String> = document.skins().flat_map(|s| s.joints().map(|j| j.name().unwrap_or_default().to_string()).collect::<Vec<_>>()).collect();
        let mut all = vec![];
        for p in document.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()) {
            let reader = p.reader(|b| (b.index() == 0).then_some(&blob[..]));
            let pos: Vec<Vec3> = reader.read_positions().ok_or("a piece of clothing has no corners")?.map(Vec3::from).collect();
            let normal: Vec<Vec3> = reader.read_normals().ok_or("a piece of clothing has no directions")?.map(Vec3::from).collect();
            let uv: Vec<Vec2> = reader.read_tex_coords(0).ok_or("a piece of clothing has no places in its picture")?.into_f32().map(Vec2::from).collect();
            let joints = reader.read_joints(0).ok_or("a piece of clothing has no bones")?.into_u16();
            let parts = reader.read_weights(0).ok_or("a piece of clothing has no bones")?.into_f32();
            let who: Vec<Vec<(usize, f32)>> = joints.zip(parts).map(|(j, w)| j.into_iter().map(usize::from).zip(w).filter(|w| w.1 > 0.0).collect()).collect();
            let indices: Vec<u32> = reader.read_indices().ok_or("a piece of clothing has no triangles")?.into_u32().collect();
            let n = pos.len();
            if [normal.len(), uv.len(), who.len()] != [n; 3] || indices.iter().any(|i| *i as usize >= n) || who.iter().flatten().any(|w| w.0 >= bones.len()) {
                return Err("a piece of clothing is damaged".into());
            }
            all.push(Body { material: p.material().name().unwrap_or_default().into(), pos, normal, uv, bones: bones.clone(), who, indices });
        }
        Ok(all)
    }

    /// Its picture and the shade in its folds, in the colours for the cloth, the details and the trim. `own` may colour some places differently.
    pub fn paint(&self, [main, detail, trim]: [Vec3; 3], own: impl Fn(Vec2) -> Option<Vec3> + Sync) -> Result<(Canvas, Canvas), String> {
        let masks = image::load_from_memory_with_format(&self.masks, image::ImageFormat::Png).map_err(|e| format!("the masks of a piece of clothing can't be read: {e}"))?.to_rgba8();
        let (w, h) = masks.dimensions();
        let mask = |p: Vec2| masks.get_pixel(((p.x * w as f32) as u32).min(w - 1), ((p.y * h as f32) as u32).min(h - 1)).0.map(|v| v as f32 / 255.0);
        let mut color = Canvas::new(w as usize, main);
        color.all(|p| {
            let [ink, _, second, rest] = mask(p);
            let c = own(p).unwrap_or(main).lerp(detail, second).lerp(trim, 1.0 - rest);
            // A pen's line in the darkest tone of the cloth itself. On black cloth it has to be a lighter one to be seen at all.
            let grey = c.dot(vec3(0.3, 0.6, 0.1));
            let line = (c * 0.16).lerp(c * 1.9 + 0.10, smooth(0.16, 0.08, grey));
            (c.lerp(line, ink * 0.94), 1.0)
        });
        let mut fine = Canvas::new(w as usize, vec3(0.5, 0.5, 1.0));
        fine.change(Vec2::ZERO, Vec2::ONE, |p, o| o[3] = mask(p)[1]);
        Ok((color, fine))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clothes_keep_to_their_limits() {
        for (wear, most, names) in [(&TEE, 18_000, ["tee", "lining"]), (&TROUSERS, 33_000, ["trousers", "lining"]), (&SHOE, 3_500, ["shoe"; 2]), (&VEST, 3_000, ["gear"; 2]), (&KNEE, 1_300, ["gear"; 2]), (&HELMET, 2_200, ["gear"; 2])] {
            let all = wear.read().unwrap();
            assert!(all.iter().map(|b| b.indices.len() / 3).sum::<usize>() <= most);
            for b in &all {
                assert!(names.contains(&b.material.as_str()), "{}", b.material);
                assert!(b.pos.iter().all(|p| p.is_finite() && p.y > -0.001 && p.y < 1.72 && p.x.abs() < 0.4 && p.z.abs() < 0.2));
                assert!(b.uv.iter().all(|p| p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all()));
            }
            wear.paint([Vec3::ONE, Vec3::ZERO, Vec3::ZERO], |_| None).unwrap();
        }
    }
}

//! Hard parts for characters that were modelled with Claude's 3D Builds and ship inside the engine.
//!
//! A part is a GLB file in `parts/`: in metres, Y up, looking towards +Z, with its origin where it is attached and without pictures.
//! Its materials are called `metal`, `trim`, `gem`, `glow` and `cloth`, and get the colours of the character that wears it.
//! At most 4,000 triangles for something on the head, 2,500 for a shoulder, 600 for a brooch or a buckle.

use glam::*;

pub const THORNED_CROWN: &[u8] = include_bytes!("parts/thorned-crown.glb");
pub const RAVEN_MASK: &[u8] = include_bytes!("parts/raven-mask.glb");
pub const BROOCH: &[u8] = include_bytes!("parts/thorn-star-brooch.glb");
pub const BUCKLE: &[u8] = include_bytes!("parts/gothic-buckle.glb");

/// Armour that belongs together, all for the left side.
pub struct Set {
    pub shoulder: &'static [u8],
    /// Made for an arm that hangs straight down, from the elbow.
    pub forearm: &'static [u8],
    /// From the knee down.
    pub shin: &'static [u8],
    pub pouch: &'static [u8],
}
macro_rules! set {
    ($name:literal) => {
        Set {
            shoulder: include_bytes!(concat!("parts/", $name, "-shoulder.glb")),
            forearm: include_bytes!(concat!("parts/", $name, "-forearm.glb")),
            shin: include_bytes!(concat!("parts/", $name, "-shin.glb")),
            pouch: include_bytes!(concat!("parts/", $name, "-pouch.glb")),
        }
    };
}
/// In the order of `character::Style`.
pub const SETS: [Set; 3] = [set!("thorn"), set!("knight"), set!("ranger")];

/// The corners, directions and triangles of everything that is made of one material.
pub struct Body {
    pub material: String,
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub indices: Vec<u32>,
}

pub fn read(file: &[u8]) -> Result<Vec<Body>, String> {
    let gltf::Gltf { document, blob } =
        gltf::Gltf::from_slice(file).map_err(|e| format!("a part can't be read: {e}"))?;
    let blob = blob.ok_or("a part has no shapes in it")?;
    let mut all = vec![];
    for node in document.nodes() {
        let place = Mat4::from_cols_array_2d(&node.transform().matrix());
        for p in node.mesh().iter().flat_map(|m| m.primitives()) {
            let reader = p.reader(|b| (b.index() == 0).then_some(&blob[..]));
            let pos: Vec<Vec3> = reader
                .read_positions()
                .ok_or("a part has no corners")?
                .map(|v| place.transform_point3(v.into()))
                .collect();
            let normal: Vec<Vec3> = reader
                .read_normals()
                .ok_or("a part has no directions")?
                .map(|v| place.transform_vector3(v.into()).normalize_or(Vec3::Y))
                .collect();
            let indices: Vec<u32> = reader
                .read_indices()
                .ok_or("a part has no triangles")?
                .into_u32()
                .collect();
            if normal.len() != pos.len()
                || indices.len() % 3 != 0
                || indices.iter().any(|i| *i as usize >= pos.len())
            {
                return Err("a part is damaged".into());
            }
            all.push(Body {
                material: p.material().name().unwrap_or("metal").into(),
                pos,
                normal,
                indices,
            });
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_keep_to_their_limits() {
        let mut list = vec![
            (THORNED_CROWN, 4_000, 0.4),
            (RAVEN_MASK, 4_000, 0.4),
            (BROOCH, 600, 0.1),
            (BUCKLE, 600, 0.1),
        ];
        for s in &SETS {
            list.extend([
                (s.shoulder, 2_500, 0.3),
                (s.forearm, 1_500, 0.3),
                (s.shin, 2_000, 0.4),
                (s.pouch, 600, 0.1),
            ]);
        }
        for (file, most, size) in list {
            let all = read(file).unwrap();
            assert!(all.iter().map(|b| b.indices.len() / 3).sum::<usize>() <= most);
            for b in &all {
                assert!(
                    ["metal", "trim", "gem", "glow", "cloth"].contains(&b.material.as_str()),
                    "{}",
                    b.material
                );
                assert!(
                    b.pos
                        .iter()
                        .all(|p| p.is_finite() && p.abs().max_element() < size)
                );
            }
        }
    }
}

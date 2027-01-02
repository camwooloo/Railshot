//! The glass of a map that one sees through: what is behind it is in sight for the bots.
use crate::assets::materials::Material;
use crate::maps::file::MapFile;
use crate::physics::collision::Pane;
use crate::skeleton::transform_point;

/// EAresSurfaceType: the materials of glass have one of these two, and bullets cross the first one more easily.
fn is_glass(surface: i32) -> bool {
    surface == 8 || surface == 31
}

/// Nobody is seen behind the dark, the frosted and the dirty glass: they leave a seventh of the light or less.
fn is_dark(map: &MapFile, m: &Material) -> bool {
    // options and format of tools/extractor, Materials
    const POWER_OF_ALPHA: i32 = 1 << 21;
    const OF_VERTICES: i32 = 4;
    const WITH_ALPHA: i32 = 3;
    const MOST: f32 = 0.85;
    if m.options & POWER_OF_ALPHA == 0 {
        return false;
    }
    if m.options & OF_VERTICES != 0 {
        return true; // the dirt on it
    }
    let mut alpha = m.x[0];
    // the smallest image of the texture has its mean, and begins with the alpha
    let texture = usize::try_from(m.color)
        .ok()
        .and_then(|c| map.textures.get(c));
    if let Some(t) = texture
        && t.format == WITH_ALPHA
        && let Some(a) = t.mips.last().and_then(|m| m.first())
    {
        alpha *= f32::from(*a) / 255.0;
    }
    alpha.powf(m.power) > MOST
}

pub fn find_panes(map: &MapFile) -> Vec<Pane> {
    let mut r = Vec::new();
    for p in &map.pieces {
        let mesh = &map.meshes[p.mesh];
        for s in &mesh.sections {
            let Ok(k) = usize::try_from(s.material) else {
                continue;
            };
            let (Some(&m), Some(&surface)) = (p.materials.get(k), p.surfaces.get(k)) else {
                continue;
            };
            let (Some(m), surface) = (map.materials.get(m as usize), i32::from(surface)) else {
                continue;
            };
            if !is_glass(surface) || m.mode != 3 || is_dark(map, m) {
                continue;
            }
            let all = s.start as usize..(s.start + s.total) as usize;
            for t in mesh.indices.get(all).unwrap_or_default().chunks_exact(3) {
                let at = |i: usize| transform_point(mesh.vertices[t[i] as usize].p, &p.m);
                r.push(Pane {
                    corners: [at(0), at(1), at(2)],
                    surface,
                });
            }
        }
    }
    r
}

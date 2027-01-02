//! Blocks whose shape was designed as a model with Claude's 3D Builds. They have no pictures of their own: stone, metal and what glows
//! get the materials of the engine, laid over them from the sides. A new piece is a GLB file in `carved/` and one line here.

use super::ruins::{IVY, ivy, twigs};
use super::*;
use Material::*;

pub const BLOCKS: &[Block] = &[Block {
    name: "gothic-arch",
    theme: "ruins",
    about: "Tall pointed arch on two pillars, with thorns of iron and a hanging lamp of glowing stone, 3.7 m wide and 5.6 m high. One can walk through. Variants are pale stone, dark stone, and pale and overgrown",
    make: gothic_arch,
}];

/// Put the triangles of a design into the block. `stone` is its colour, `worn` how far its surface has been eaten away, in metres.
/// Returns the middle of all that glows.
fn design(m: &mut Maker, file: &[u8], stone: u32, worn: f32, glow: u32) -> Option<Vec3> {
    // The files are part of the program, and a test reads every one of them.
    let (all, buffers, _) = gltf::import_slice(file).ok()?;
    let mut light = (Vec3::ZERO, 0.0);
    for scene in all.scenes() {
        let mut todo: Vec<(gltf::Node, Mat4)> =
            scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((node, above)) = todo.pop() {
            let at = above * Mat4::from_cols_array_2d(&node.transform().matrix());
            todo.extend(node.children().map(|c| (c, at)));
            for p in node
                .mesh()
                .into_iter()
                .flat_map(|mesh| mesh.primitives().collect::<Vec<_>>())
            {
                let read = p.reader(|b| buffers.get(b.index()).map(|b| &b.0[..]));
                let Some(pos) = read.read_positions() else {
                    continue;
                };
                let pos: Vec<Vec3> = pos.map(|p| at.transform_point3(p.into())).collect();
                let normals: Vec<Vec3> = read.read_normals().map_or(vec![], |n| {
                    n.map(|n| at.transform_vector3(n.into())).collect()
                });
                let order: Vec<usize> = read.read_indices().map_or_else(
                    || (0..pos.len()).collect(),
                    |i| i.into_u32().map(|i| i as usize).collect(),
                );
                let kind = p.material().name().unwrap_or("stone").to_lowercase();
                let bare = kind.contains("stone");
                match (bare, kind.contains("glow")) {
                    (true, _) => m.paint(Stone, stone),
                    // It shines several times as bright as its paint, which has to be deep or it would turn white.
                    (_, true) => {
                        let Rgb([r, g, b]) = Rgb::hex(glow);
                        let deep = |v: u8, k: f32| ((v as f32 / 255.0).powf(k) * 104.0) as u32;
                        m.paint(
                            Glowing,
                            deep(r, 1.0) << 16 | deep(g, 1.7) << 8 | deep(b, 2.2),
                        )
                    }
                    _ => m.paint(Iron, 0x2c2a30),
                }
                // The same for every corner at one place, so that no gaps open.
                let wear = |p: Vec3| {
                    if bare {
                        let n = |k: f32, s: f32| {
                            vec3(
                                noise(p * k + s),
                                noise(p * k + s + 31.0),
                                noise(p * k + s + 67.0),
                            ) - 0.5
                        };
                        p + (n(2.3, 0.0) * 1.2 + n(9.0, 5.0) * 0.8) * worn
                    } else {
                        p
                    }
                };
                for t in order.chunks_exact(3) {
                    let (Some(a), Some(b), Some(c)) = (pos.get(t[0]), pos.get(t[1]), pos.get(t[2]))
                    else {
                        continue;
                    };
                    if kind.contains("glow") {
                        light = (light.0 + *a + *b + *c, light.1 + 3.0);
                    }
                    let n =
                        [t[0], t[1], t[2]].map(|i| normals.get(i).copied().unwrap_or(Vec3::ZERO));
                    m.tri([wear(*a), wear(*b), wear(*c)], n);
                }
            }
        }
    }
    (light.1 > 0.0).then(|| light.0 / light.1)
}

fn gothic_arch(m: &mut Maker) {
    let kind = (m.variant - 1) % 3;
    let (stone, glow) = if kind == 1 {
        (0x5e5a62, 0xff4a30)
    } else {
        (0xa8a196, 0xffa050)
    };
    if let Some(light) = design(
        m,
        include_bytes!("carved/gothic-arch.glb"),
        stone,
        0.022,
        glow,
    ) {
        m.lamp(light, glow, 1.6, 5.0);
    }
    if kind == 2 {
        let sheet = m.sheet(twigs(IVY));
        for (x, y, z, long) in [
            (-1.45f32, 3.5, 0.40f32, 2.4),
            (-1.85, 3.3, 0.1, 1.6),
            (-1.35, 3.2, -0.40, 1.9),
            (1.5, 3.3, 0.40, 1.1),
            (-0.9, 4.75, 0.34, 0.8),
            (0.75, 4.9, 0.34, 0.6),
        ] {
            let out = if x < -1.8 {
                Vec3::NEG_X
            } else {
                Vec3::Z * z.signum()
            };
            ivy(m, sheet, vec3(x, y, z), out, long);
        }
    }
}

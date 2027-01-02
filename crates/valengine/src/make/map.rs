//! Writes a map. What moves or breaks is left out.
use super::Writer;
use crate::assets::materials::{Material, Texture};
use crate::maps::file::{MAP_VERSIONS, MapFile};
use crate::math::Vec3;
use crate::physics::collision::Blocks;

/// Something that stops people or bullets.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub points: [Vec3; 3],
    pub who: Blocks,
    /// What it is made of, for steps, bullet holes and how far bullets go through (EAresSurfaceType).
    pub surface: u8,
}

/// `m`: everything but its collision, parts and sounds, which are taken from `solids` or left out.
pub fn write_map(m: &MapFile, solids: &[Solid]) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(MAP_VERSIONS[0]);
    o.one(m.sun).one(m.sun_color).one(m.indirect_light);
    o.one(m.fog);
    o.int(m.reflection.len());
    for q in &m.reflection {
        o.list(q);
    }
    o.list(&m.spawn_points);
    write_materials(&mut o, &m.textures, &m.materials);
    for a in &m.materials {
        o.one(a.x);
    }
    o.int(m.meshes.len());
    for q in &m.meshes {
        o.text(&q.name);
        o.int(q.vertices.len());
        o.int(q.indices.len()).int(q.sections.len());
        o.many(&q.vertices).many(&q.indices).many(&q.sections);
    }
    o.list(&m.colors);
    o.int(m.pieces.len());
    for p in &m.pieces {
        o.int(p.mesh).one(p.m).list(&p.materials).many(&p.surfaces);
        o.many(&[p.colors, p.light, p.shadow]).one(p.light_decal);
    }
    for who in [Blocks::Everything, Blocks::Player, Blocks::BulletsAndSight] {
        let these = || solids.iter().filter(|s| s.who == who);
        o.int(these().count());
        these().for_each(|s| _ = o.one(s.points));
        these().for_each(|s| _ = o.one(s.surface));
    }
    o.int(m.fall_zones.len());
    for z in &m.fall_zones {
        let z = z.straight();
        o.one(z.min).one(z.max);
    }
    // no parts, no sounds of them
    o.int(0).int(0);
    o.0
}

pub fn write_materials(o: &mut Writer, textures: &[Texture], materials: &[Material]) {
    o.int(textures.len());
    for t in textures {
        o.one(t.format).flag(t.srgb);
        o.one(t.w).one(t.h).int(t.mips.len());
        for mip in &t.mips {
            o.list(mip);
        }
    }
    o.int(materials.len());
    for a in materials {
        o.text(&a.name);
        o.many(&[a.mode, a.color, a.normal, a.mra]).one(a.tint);
        o.many(&[a.color2, a.normal2, a.mra2, a.options]);
        o.one(a.tint2).one(a.ao).one(a.power).one(a.glow);
    }
}

/// An uncompressed picture, BGRA, with smaller ones down to a point. `rgba`: `w` * `h` * 4 bytes.
pub fn picture(w: u32, h: u32, srgb: bool, rgba: &[u8]) -> Texture {
    let mut now: Vec<[u8; 4]> = rgba
        .chunks_exact(4)
        .map(|p| [p[2], p[1], p[0], p[3]])
        .collect();
    let (mut a, mut b) = (w as usize, h as usize);
    let mut mips = vec![now.as_flattened().to_vec()];
    while a > 1 || b > 1 {
        let (wide, high) = ((a / 2).max(1), (b / 2).max(1));
        let at = |x: usize, y: usize| now[y.min(b - 1) * a + x.min(a - 1)];
        now = (0..wide * high)
            .map(|k| {
                let (x, y) = (k % wide * 2, k / wide * 2);
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                std::array::from_fn(|c| {
                    let sum: u32 = four.iter().map(|p| u32::from(p[c])).sum();
                    ((sum + 2) / 4) as u8
                })
            })
            .collect();
        (a, b) = (wide, high);
        mips.push(now.as_flattened().to_vec());
    }
    Texture {
        format: 87,
        srgb,
        w,
        h,
        mips,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::materials::USUAL_X;
    use crate::maps::file::{Mesh, Piece, Section, SpawnPoint, Vertex};
    use crate::math::{Box3, vec3};
    use crate::physics::collision::FallZone;

    #[test]
    fn a_written_map_can_be_read() {
        let corner = |x: f32, y: f32| Vertex {
            p: vec3(x, y, 0.0),
            n: vec3(0.0, 0.0, 1.0),
            uv: [x / 200.0, y / 200.0],
            light: [0.0; 2],
        };
        let material = Material {
            name: "floor".into(),
            mode: 1,
            color: 0,
            normal: -1,
            mra: -1,
            tint: [1.0, 0.5, 0.25],
            color2: -1,
            normal2: -1,
            mra2: -1,
            options: 0,
            tint2: [1.0; 3],
            ao: [0.0; 3],
            power: 1.0,
            glow: 0.0,
            x: USUAL_X,
        };
        let zone = Box3 {
            min: vec3(-1., -2., -3.),
            max: vec3(1., 5., 4.),
        };
        let m = MapFile {
            sun: vec3(0.0, 0.0, 1.0),
            sun_color: vec3(1.0, 1.0, 1.0),
            spawn_points: vec![SpawnPoint {
                pos: vec3(1.0, 2.0, 3.0),
                yaw: 0.5,
            }],
            textures: vec![picture(4, 2, true, &[7; 32])],
            materials: vec![material],
            meshes: vec![Mesh {
                more: Vec::new(),
                name: "floor".into(),
                vertices: vec![corner(0., 0.), corner(900., 0.), corner(0., 900.)],
                indices: vec![0, 1, 2],
                sections: vec![Section {
                    material: 0,
                    start: 0,
                    total: 3,
                }],
            }],
            pieces: vec![Piece {
                mesh: 0,
                m: std::array::from_fn(|k| f32::from(u8::from(k % 5 == 0))),
                materials: vec![0],
                surfaces: vec![1],
                colors: -1,
                light: -1,
                shadow: -1,
                light_decal: [0.0; 20],
            }],
            fall_zones: vec![FallZone::of(&zone)],
            ..MapFile::default()
        };
        let solid = |who| Solid {
            points: [vec3(0., 0., 0.), vec3(900., 0., 0.), vec3(0., 900., 0.)],
            who,
            surface: 6,
        };
        let solids = [solid(Blocks::Player), solid(Blocks::Everything)];
        let r = MapFile::read(&write_map(&m, &solids)).unwrap();
        assert_eq!((&r.textures, &r.materials), (&m.textures, &m.materials));
        assert_eq!(r.textures[0].mips.len(), 3);
        assert_eq!(r.meshes[0].vertices, m.meshes[0].vertices);
        assert_eq!(r.spawn_points, m.spawn_points);
        assert_eq!((r.pieces.len(), r.fall_zones.len()), (1, 1));
        let corner = r.fall_zones[0].straight().max - zone.max;
        assert!(corner.x.abs() + corner.y.abs() + corner.z.abs() < 1e-4);
        assert!(r.parts.is_empty());
    }
}

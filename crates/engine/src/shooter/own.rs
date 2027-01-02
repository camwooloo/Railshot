//! A scene of Railshot as a map for the shooter. It is written as a file in the shooter's own format, so everything there works with it:
//! walking, cover, bullets through thin walls, bots, matches and the shop.

use super::air;
use crate::assets::{Library, Model};
use crate::mesh::{Mesh, tangent_for};
use crate::render::{BRIGHTNESS, MATERIALS};
use crate::scene::{Material, Object, Rgb, Scene, Shape};
use crate::surface::Surface;
use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use image::RgbaImage;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;
use std::ops::Range;
use valengine::assets::materials as val;
use valengine::make::map::{Solid, picture, write_map};
use valengine::make::pack::packed;
use valengine::maps::file as map;
use valengine::math::{Box3, Vec3 as V};
use valengine::physics::collision::{Blocks, FallZone};

/// Its units in one of our metres.
const UNITS: f32 = 100.0;
/// Width of the pictures of built-in materials, and the most that others get.
const PICTURE: u32 = 512;
const WIDEST: u32 = 1024;
/// How much brighter than its colour the pattern of something painted can be.
pub(super) const PEAK: f32 = 1.0 + 0.45 * 0.5;

/// The numbers of a material that stays as its picture is: brightness, metal, what the light reaches, and how often a second layer repeats.
const PLAIN: [f32; 20] = {
    let mut x = [0.0; 20];
    (x[0], x[1], x[2], x[3]) = (1.0, 1.0, 1.0, 1.0);
    (x[4], x[7]) = (1.0, 1.0);
    x
};

/// Ours has Y up and is right-handed, theirs has Z up and is left-handed. Changing the two places does both.
fn way(v: Vec3) -> V {
    V { x: v.x, y: v.z, z: v.y }
}
fn place(v: Vec3) -> V {
    way(v * UNITS)
}
fn light(v: Vec3) -> V {
    V { x: v.x, y: v.y, z: v.z }
}

/// What something is made of, for steps, bullet holes, and how far bullets go through.
fn made_of(m: Material) -> u8 {
    const CONCRETE: u8 = 1;
    const METAL: u8 = 5;
    const WOOD: u8 = 6;
    const EARTH: u8 = 3;
    match m {
        Material::Steel | Material::Iron | Material::Gold => METAL,
        Material::Walnut => WOOD,
        Material::Grass => EARTH,
        _ => CONCRETE,
    }
}
pub(super) fn material_of(code: u32) -> Material {
    Material::ALL.get((code >> 24 & 15) as usize).copied().unwrap_or(Material::Plain)
}
fn leaf(code: u32) -> bool {
    code >> 31 == 1 && code & crate::kit::LEAF != 0
}

/// Only the pattern of a built-in material, for any colour: how much brighter and darker than that colour each place is.
pub(super) fn painted(material: Material, color: &RgbaImage) -> RgbaImage {
    let mut made = color.clone();
    for c in made.pixels_mut() {
        let bright = Rgb([c[0], c[1], c[2]]).linear().dot(vec3(0.2126, 0.7152, 0.0722)) / BRIGHTNESS[material as usize];
        let [r, g, b] = Rgb::from_linear(Vec3::splat((1.0 - 0.45 + 0.45 * bright.clamp(0.3, 1.5)) / PEAK)).0;
        c.0 = [r, g, b, 255];
    }
    made
}

/// What a stretch of a shape looks like.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Paint {
    Built { material: Material, color: Option<[u8; 3]>, glow: u32 },
    /// One of the materials made of pictures, by its place in `seen`.
    Picture { of: usize, tint: Option<[u8; 3]> },
}

/// Somebody who can paint built-in materials: the renderer, or a stand-in for tests.
pub type Painter<'a> = &'a dyn Fn(Material, u32) -> [RgbaImage; 2];

struct Maker<'a> {
    map: map::MapFile,
    solids: Vec<Solid>,
    painter: Painter<'a>,
    seen: Vec<&'a Surface>,
    /// Where the paints are among the materials of the map.
    paints: HashMap<Paint, u32>,
    /// The picture of a built-in material: as it is, or only its pattern for other colours.
    built: HashMap<(Material, bool), i32>,
    pictures: HashMap<usize, i32>,
    /// By shape, size and paint. Things that are the same share one.
    meshes: HashMap<(usize, [u32; 3], Paint), (usize, Vec<Paint>)>,
    /// What one bumps into, by shape and size.
    walls: HashMap<(usize, [u32; 3]), Vec<u32>>,
    notes: Vec<String>,
    /// Where the colours of each mesh begin; -1: none.
    dark: Vec<i32>,
    /// What gives shade, for the light in it.
    shade: air::Walls,
    /// From and to where that light is worked out.
    reach: (Vec3, Vec3),
}

/// An option of a material in `scene.wgsl`: its light in the shade is in the picture where others have metal and roughness.
const AIRY: i32 = 1 << 27;
/// How much of the light in the air reaches people and what they hold, next to what the places around them get.
const HELD: f32 = 1.5;

/// The file, the one beside it with the light for people and what they hold, and what could not come along.
pub struct Made {
    pub map: Vec<u8>,
    pub air: Option<Vec<u8>>,
    /// What the map that is shown in the game says at which place.
    pub names: String,
    /// Where the two sides start and where the charge has to go, for whoever looks for that in `valengine::rounds::field`.
    pub sites: String,
    pub notes: Vec<String>,
}

/// A scene as a map.
pub fn level(scene: &Scene, library: &Library, painter: Painter) -> Result<Made, String> {
    let mut m = Maker {
        map: map::MapFile::default(),
        solids: vec![],
        painter,
        seen: vec![],
        paints: HashMap::new(),
        built: HashMap::new(),
        pictures: HashMap::new(),
        meshes: HashMap::new(),
        walls: HashMap::new(),
        notes: vec![],
        dark: vec![],
        shade: air::Walls::default(),
        reach: (Vec3::MAX, Vec3::MIN),
    };
    m.light(scene);
    let shapes: HashMap<Shape, Mesh> = crate::mesh::DRAWN.into_iter().map(|s| (s, Mesh::of(s))).collect();
    for o in scene.objects.iter().filter(|o| scene.player.body != Some(o.id)) {
        m.object(o, library, &shapes);
    }
    if m.solids.is_empty() {
        return Err("there is nothing in this scene to stand on".into());
    }
    if scene.land.is_some() {
        m.notes.push("The land of open worlds doesn't come along yet".into());
    }
    m.starts(scene);
    m.edge();
    m.notes.sort();
    m.notes.dedup();
    let air = m.air(scene);
    Ok(Made { map: write_map(&m.map, &m.solids), air, names: names(scene), sites: sites(scene), notes: m.notes })
}

/// Triangles of a shape, and which of them have pictures.
struct Faces {
    indices: Vec<u32>,
    groups: Vec<(Range<u32>, usize)>,
}

/// As few triangles as it takes to be off by no more than so many metres. The shooter draws what is far away like what is near.
fn simple(mesh: &Mesh, size: Vec3, allowed: f32) -> Faces {
    let bare = mesh.groups.first().map_or(mesh.indices.len(), |g| g.0.start as usize);
    let places: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| (Vec3::from(v.pos) * size).to_array()).collect();
    let normals: Vec<f32> = mesh.vertices.iter().flat_map(|v| v.normal).collect();
    // Corners in one place that differ in colour, or in where they are on a picture, have to stay apart.
    let mut first: HashMap<[u32; 3], usize> = HashMap::with_capacity(places.len());
    let mut keep = vec![SimplifyVertex::None; places.len()];
    for (i, v) in mesh.vertices.iter().enumerate() {
        let j = *first.entry(places[i].map(|p| (p + 0.0).to_bits())).or_insert(i);
        let w = &mesh.vertices[j];
        if v.part != w.part || !mesh.groups.is_empty() && v.uv != w.uv {
            (keep[i], keep[j]) = (SimplifyVertex::Protect, SimplifyVertex::Protect);
        }
    }
    let options = SimplifyOptions::Sparse | SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive | SimplifyOptions::Prune;
    let fewer = |list: &[u32]| match VertexDataAdapter::new(bytemuck::cast_slice(&places), 12, 0) {
        Ok(points) if list.len() > 600 => {
            let less = meshopt::simplify_with_attributes_and_locks(list, &points, &normals, &[allowed * 0.5; 3], 12, &keep, 0, allowed, options, None);
            meshopt::optimize_vertex_cache(&less, places.len())
        }
        _ => list.to_vec(),
    };
    let mut f = Faces { indices: fewer(&mesh.indices[..bare]), groups: vec![] };
    for (r, picture) in &mesh.groups {
        let from = f.indices.len() as u32;
        f.indices.extend(fewer(&mesh.indices[r.start as usize..r.end as usize]));
        f.groups.push((from..f.indices.len() as u32, *picture));
    }
    f
}

/// What one bumps into: without what sticks out less than two centimetres, or more on a mountain, and however it is painted.
fn rough(mesh: &Mesh, size: Vec3) -> Vec<u32> {
    let places: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| (Vec3::from(v.pos) * size).to_array()).collect();
    let solid: Vec<u32> = mesh.indices.chunks_exact(3).filter(|t| !leaf(mesh.vertices[t[0] as usize].part)).flatten().copied().collect();
    let Ok(points) = VertexDataAdapter::new(bytemuck::cast_slice(&places), 12, 0) else { return solid };
    let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive | SimplifyOptions::Prune;
    let less = meshopt::simplify(&solid, &points, 12, if size.max_element() > 40.0 { size.max_element() * 0.003 } else { 0.02 }, options, None);
    if less.is_empty() { solid } else { less }
}

impl<'a> Maker<'a> {
    fn light(&mut self, scene: &Scene) {
        let e = &scene.environment;
        let (turn, height) = (e.sun_turn.to_radians(), e.sun_height.to_radians());
        self.map.sun = way(vec3(-turn.sin() * height.cos(), height.sin(), -turn.cos() * height.cos()));
        self.map.sun_color = light(e.sun_color.linear() * (e.sun_strength * 0.19).min(1.2));
        self.map.indirect_light = light(Vec3::ONE);
        // How thick, how quickly thinner further up, from which height, and from how far away. Then its colour, and the most of it.
        let c = e.mist.linear().lerp(e.sky_horizon.linear(), e.sky_strength.min(1.0));
        self.map.fog = [e.mist_density * 0.25 / UNITS, 0.0005, 0.0, 800.0, c.x, c.y, c.z, 0.9, 0.0, 0.0, 0.0, 0.0];
    }

    /// The light in the shade, as a picture that every material reads. Returns what people get of it.
    fn air(&mut self, scene: &Scene) -> Option<Vec<u8>> {
        let e = &scene.environment;
        let turned = |v: V| vec3(v.x, v.y, v.z);
        let strong = e.sky_strength.clamp(0.3, 1.5);
        let sun = air::Sun {
            way: turned(self.map.sun),
            color: turned(self.map.sun_color) * 2.0,
            above: e.sky_top.linear().lerp(Vec3::splat(0.8), 0.35) * 2.1 * strong,
            horizon: e.sky_horizon.linear().lerp(Vec3::splat(0.9), 0.4) * 1.55 * strong,
        };
        let (low, high) = self.reach;
        if low.cmpgt(high).any() {
            return None;
        }
        let a = air::fill(&self.shade, &sun, low - 1.0, high + 1.0)?;
        let (image, row) = a.picture();
        if image.width().max(image.height()) > 8192 {
            return None;
        }
        let mut picture = picture(image.width(), image.height(), false, &image);
        picture.mips.truncate(1);
        self.map.textures.push(picture);
        let k = self.map.textures.len() as i32 - 1;
        let to = a.low * UNITS;
        for m in self.map.materials.iter_mut().filter(|m| m.mode <= 2) {
            (m.mra, m.options) = (k, m.options | AIRY | 1);
            m.x[8..16].copy_from_slice(&[to.x, to.y, to.z, 1.0 / (a.cell * UNITS), a.n.x as f32, a.n.y as f32, a.n.z as f32, row as f32]);
        }
        Some(a.samples(HELD))
    }

    fn see(&mut self, s: &'a Surface) -> usize {
        self.seen.iter().position(|q| std::ptr::eq(*q, s)).unwrap_or_else(|| {
            self.seen.push(s);
            self.seen.len() - 1
        })
    }

    fn object(&mut self, o: &Object, library: &'a Library, shapes: &HashMap<Shape, Mesh>) {
        let mut model: Option<&'a Model> = None;
        let mut index = library.models.len() + o.shape as usize;
        if o.shape == Shape::Model {
            let Some(i) = o.model.as_deref().and_then(|n| library.find(n)) else { return };
            let m = &library.models[i].1;
            if m.drawing.is_some() {
                return self.notes.push("Drawn models don't come along".into());
            }
            // Somebody who walks around is no part of the place.
            if m.rig.is_some() {
                return self.notes.push("Characters of the scene stay behind: bots take their place".into());
            }
            (model, index) = (Some(m), i);
        }
        let Some(mesh) = model.map(|m| &m.mesh).or_else(|| shapes.get(&o.shape)) else { return };
        let (turn, at, size) = (o.quat(), o.pos(), o.scale());
        if o.visible {
            let tint = o.tint.map(|c| c.0);
            let surface = if model.is_some() { None } else { o.surface.as_deref().and_then(|s| library.find_surface(s)) };
            let own = match surface {
                Some(i) => Paint::Picture { of: self.see(&library.surfaces[i].1), tint },
                None => Paint::Built { material: o.material, color: tint, glow: if o.material == Material::Glowing { o.glow.to_bits() } else { 0 } },
            };
            let key = (index, size.to_array().map(f32::to_bits), own);
            if !self.meshes.contains_key(&key) {
                let made = self.mesh(&o.name, mesh, model.map_or(&[], |m| &m.surfaces), size, own, tint);
                self.meshes.insert(key, made);
            }
            let (id, paints) = self.meshes[&key].clone();
            let surfaces = paints.iter().map(|p| if let Paint::Built { material, .. } = p { made_of(*material) } else { 1 }).collect();
            let materials = paints.into_iter().map(|p| self.paint(p)).collect();
            self.map.pieces.push(map::Piece { mesh: id, m: matrix(turn, at), materials, surfaces, colors: self.dark[id], light: -1, shadow: -1, light_decal: [0.0; 20] });
        }
        // Ground that lies on something solid, and roofs of cloth, give shade too.
        let broad = o.visible && mesh.groups.is_empty() && {
            let (low, high) = mesh.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.pos.into()), b.max(v.pos.into())));
            let mut s = ((high - low) * size).to_array();
            s.sort_by(f32::total_cmp);
            s[1] > 1.8
        };
        if o.solid || broad {
            let who = if o.visible { Blocks::Everything } else { Blocks::Player };
            let faces = self.walls.entry((index, size.to_array().map(f32::to_bits))).or_insert_with(|| rough(mesh, size));
            let points: Vec<V> = mesh.vertices.iter().map(|v| place(at + turn * (Vec3::from(v.pos) * size))).collect();
            let first = self.shade.points.len() as u32;
            let seen = o.visible && o.material != Material::Glowing;
            if seen {
                self.shade.points.extend(points.iter().map(|p| vec3(p.x, p.y, p.z) / UNITS));
                if size.max_element() < 40.0 {
                    for p in &self.shade.points[first as usize..] {
                        self.reach = (self.reach.0.min(*p), self.reach.1.max(*p));
                    }
                }
            }
            let own = o.tint.map_or_else(|| if o.material == Material::Grass { vec3(0.13, 0.15, 0.08) } else { Vec3::splat(BRIGHTNESS[o.material as usize]) }, |c| c.linear());
            for t in faces.chunks_exact(3) {
                let code = mesh.vertices[t[0] as usize].part;
                let surface = made_of(if code == 0 { o.material } else { material_of(code) });
                if seen {
                    // The other way round, as these places are left-handed.
                    self.shade.faces.push([t[0], t[2], t[1]].map(|i| first + i));
                    self.shade.colors.push(if code == 0 { own } else { Rgb([(code >> 16) as u8, (code >> 8) as u8, code as u8]).linear() });
                }
                if !o.solid {
                    continue;
                }
                self.solids.push(Solid { points: [0, 1, 2].map(|k| points[t[k] as usize]), who, surface });
            }
        }
    }

    /// One shape in its size, in stretches of one paint each.
    fn mesh(&mut self, name: &str, mesh: &Mesh, surfaces: &'a [Surface], size: Vec3, own: Paint, tint: Option<[u8; 3]>) -> (usize, Vec<Paint>) {
        // Houses and hills are never seen from as near as a crate.
        let allowed = match size.max_element() {
            far if far > 40.0 => far * 0.004,
            far if far > 6.0 => 0.06,
            _ => 0.003,
        };
        let faces = simple(mesh, size, allowed);
        let groups: Vec<_> = faces.groups.iter().filter_map(|(r, k)| Some((r.clone(), self.see(surfaces.get(*k)?)))).collect();
        let mut parts: Vec<(Paint, Vec<u32>)> = vec![];
        let mut within: Vec<bool> = vec![];
        let mut made = map::Mesh { name: name.into(), ..Default::default() };
        // The same corner can lie in stretches with pictures of another size.
        let mut places: HashMap<(u32, usize, bool), u32> = HashMap::new();
        for (t, three) in faces.indices.chunks_exact(3).enumerate() {
            let code = mesh.vertices[three[0] as usize].part;
            let paint = match groups.iter().find(|g| g.0.contains(&(t as u32 * 3))) {
                Some((_, of)) => Paint::Picture { of: *of, tint },
                None if code == 0 => own,
                None => {
                    let material = material_of(code);
                    let color = tint.unwrap_or([(code >> 16) as u8, (code >> 8) as u8, code as u8]);
                    let glow = if material == Material::Glowing { 2.0f32.to_bits() } else { 0 };
                    Paint::Built { material, color: Some(color), glow }
                }
            };
            let k = parts.iter().position(|p| p.0 == paint).unwrap_or_else(|| {
                parts.push((paint, vec![]));
                parts.len() - 1
            });
            // A corner in a hollow is darker. On a large triangle that would reach across a whole wall.
            let [a, b, c] = [0, 1, 2].map(|q| Vec3::from(mesh.vertices[three[q] as usize].pos) * size);
            let small = a.distance(b).max(b.distance(c)).max(c.distance(a)) < 0.45;
            for i in three {
                let at = *places.entry((*i, k, small)).or_insert_with(|| {
                    let v = &mesh.vertices[*i as usize];
                    let n = Vec3::from(v.normal);
                    // Models with pictures know their place on them. On everything else they repeat every so many metres.
                    let uv = if v.part >> 30 == 3 && !leaf(v.part) {
                        v.uv
                    } else {
                        let t = if v.tangent == [0.0; 3] { tangent_for(n) } else { v.tangent.into() };
                        let tile = match paint {
                            Paint::Built { material, .. } => MATERIALS[material as usize][0],
                            Paint::Picture { of, .. } => self.seen[of].info.tile,
                        };
                        [v.uv[0] * (t * size).length() / tile, -v.uv[1] * (n.cross(t) * size).length() / tile]
                    };
                    let n = (n / size.max(Vec3::splat(1e-4))).normalize_or(Vec3::Y);
                    made.vertices.push(map::Vertex { p: place(Vec3::from(v.pos) * size), n: way(n), uv, light: [0.0; 2] });
                    within.push(small);
                    made.vertices.len() as u32 - 1
                });
                parts[k].1.push(at);
            }
        }
        for (k, (_, all)) in parts.iter().enumerate() {
            made.sections.push(map::Section { material: k as i32, start: made.indices.len() as i32, total: all.len() as i32 });
            made.indices.extend(all);
        }
        // Mountains have none, and what shines has no shade.
        let first = if size.max_element() < 40.0 && within.contains(&true) {
            let points: Vec<Vec3> = made.vertices.iter().map(|v| vec3(v.p.x, v.p.y, v.p.z) / UNITS).collect();
            let normals: Vec<Vec3> = made.vertices.iter().map(|v| vec3(v.n.x, v.n.y, v.n.z).normalize_or(Vec3::Z)).collect();
            let all: Vec<[u32; 3]> = made.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
            let open = air::hollows(&points, &normals, &within, &all, 0.35);
            self.map.colors.extend(open.iter().map(|o| ((0.32 + 0.68 * o) * 255.0) as u32 * 0x10101 | 0xff00_0000));
            (self.map.colors.len() - open.len()) as i32
        } else {
            -1
        };
        self.dark.push(first);
        self.map.meshes.push(made);
        (self.map.meshes.len() - 1, parts.into_iter().map(|p| p.0).collect())
    }

    fn paint(&mut self, p: Paint) -> u32 {
        if let Some(k) = self.paints.get(&p) {
            return *k;
        }
        let one = [1.0; 3];
        let mut made = val::Material { name: String::new(), mode: 1, color: -1, normal: -1, mra: -1, tint: one, color2: -1, normal2: -1, mra2: -1, options: 0, tint2: one, ao: [0.0; 3], power: 1.0, glow: 0.0, x: PLAIN };
        match p {
            Paint::Built { material, color, glow } => {
                made.name = format!("{material:?}");
                let color = color.map(|c| Rgb(c).linear());
                match material {
                    Material::Glowing => {
                        (made.tint, made.options, made.glow) = ([0.0; 3], 8, 1.0);
                        made.tint2 = (color.unwrap_or(Vec3::splat(0.6)) * f32::from_bits(glow).clamp(0.5, 8.0)).to_array();
                    }
                    Material::Plain => made.tint = color.unwrap_or(Vec3::splat(0.6)).to_array(),
                    _ => {
                        made.color = self.built(material, color.is_some());
                        made.tint = color.map_or(one, |c| (c * PEAK).to_array());
                    }
                }
            }
            Paint::Picture { of, tint } => {
                let s = self.seen[of];
                made.name = s.info.about.clone();
                made.color = self.surface(of);
                let base = if s.color.is_some() { Vec3::ONE } else { s.info.color.into() };
                made.tint = (base * tint.map_or(Vec3::ONE, |c| Rgb(c).linear())).to_array();
                made.mode = if s.info.cutout { 2 } else { 1 };
            }
        }
        let k = self.map.materials.len() as u32;
        self.map.materials.push(made);
        self.paints.insert(p, k);
        k
    }

    fn add_picture(&mut self, p: &RgbaImage) -> i32 {
        self.map.textures.push(packed(picture(p.width(), p.height(), true, p)));
        self.map.textures.len() as i32 - 1
    }

    fn built(&mut self, material: Material, pattern: bool) -> i32 {
        if let Some(k) = self.built.get(&(material, pattern)) {
            return *k;
        }
        let [mut color, fine] = (self.painter)(material, PICTURE);
        // Nothing here shades the bumps of a material, so its picture gets the depth of its joints and a little light from one side.
        for (c, f) in color.pixels_mut().zip(fine.pixels()) {
            let [x, y, _, deep] = f.0.map(|v| f32::from(v) / 255.0);
            let shade = (0.45 + 0.55 * deep) * (1.0 + (x - 0.5) * 0.5 + (y - 0.5) * 0.7);
            let mut all = Rgb([c[0], c[1], c[2]]).linear();
            if pattern {
                let bright = all.dot(vec3(0.2126, 0.7152, 0.0722)) / BRIGHTNESS[material as usize];
                all = Vec3::splat((1.0 - 0.22 + 0.22 * bright.clamp(0.4, 1.5)) / PEAK);
            }
            let [r, g, b] = Rgb::from_linear(all * shade).0;
            c.0 = [r, g, b, 255];
        }
        let k = self.add_picture(&color);
        self.built.insert((material, pattern), k);
        k
    }

    fn surface(&mut self, of: usize) -> i32 {
        let Some(p) = &self.seen[of].color else { return -1 };
        if let Some(k) = self.pictures.get(&of) {
            return *k;
        }
        let (w, h) = p.dimensions();
        let k = if w.max(h) > WIDEST {
            let size = |v: u32| (v * WIDEST / w.max(h)).max(1);
            self.add_picture(&image::imageops::resize(&**p, size(w), size(h), image::imageops::FilterType::Triangle))
        } else {
            self.add_picture(p)
        };
        self.pictures.insert(of, k);
        k
    }

    /// Where people come into the game: the start of the scene, and every object whose name begins with `spawn`.
    fn starts(&mut self, scene: &Scene) {
        self.map.spawn_points.push(map::SpawnPoint { pos: place(scene.spawn.into()), yaw: toward(scene.spawn_yaw) });
        for o in scene.objects.iter().filter(|o| o.name.to_lowercase().starts_with("spawn")) {
            let foot = o.pos() - Vec3::Y * o.size[1] * 0.5;
            self.map.spawn_points.push(map::SpawnPoint { pos: place(foot), yaw: toward(o.rotation[1]) });
        }
    }

    /// Whoever falls below everything comes back.
    fn edge(&mut self) {
        let all = self.solids.iter().flat_map(|s| s.points).map(|p| vec3(p.x, p.y, p.z));
        let (low, high) = all.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let (low, high) = (low - 100.0 * UNITS, high.with_z(low.z - 5.0 * UNITS) + vec3(100.0, 100.0, 0.0) * UNITS);
        self.map.fall_zones.push(FallZone::of(&Box3 { min: light(low), max: light(high) }));
    }
}

/// Where somebody looks who is turned so far in the scene.
fn toward(yaw: f32) -> f32 {
    (-yaw.to_radians().cos()).atan2(-yaw.to_radians().sin())
}

/// The goals are those of a plan, or objects such as "goal A", as large as they are. The sides start at "spawn attackers" and "spawn defenders".
fn sites(scene: &Scene) -> String {
    let mut all = String::new();
    let mut goal = |name: &str, a: Vec3, b: Vec3| {
        let (a, b) = (place(a), place(b));
        all += &format!("goal {name} {:.0} {:.0} {:.0} {:.0} {:.0} {:.0}\n", a.x, a.y, a.z, b.x, b.y, b.z);
    };
    for o in &scene.objects {
        let called = o.name.strip_prefix("goal ").or_else(|| o.name.strip_prefix("Goal "));
        if let Some(n) = called.and_then(|n| n.split_whitespace().next()) {
            // Turned boxes count as the upright one around them.
            let turn = Mat3::from_quat(o.quat());
            let size = Vec3::from(o.size) * 0.5;
            let half = turn.x_axis.abs() * size.x + turn.y_axis.abs() * size.y + turn.z_axis.abs() * size.z;
            goal(n, o.pos() - half, o.pos() + half);
        }
        let Some((rows, heights)) = o.data.get("plan").map(|p| (letters(&p["rows"]), letters(&p["heights"]))) else { continue };
        let (high, wide) = (rows.len() as f32, rows.first().map_or(0, Vec::len) as f32);
        for name in ['A', 'B', 'C'] {
            let (mut low, mut top) = (Vec3::MAX, Vec3::MIN);
            for (y, row) in rows.iter().enumerate() {
                for (x, _) in row.iter().enumerate().filter(|(_, k)| **k == name) {
                    let up = heights.get(y).and_then(|h| h.get(x)?.to_digit(10)).unwrap_or(0) as f32;
                    let c = (vec2(x as f32, y as f32) - vec2(wide, high) / 2.0) * crate::plan::CELL;
                    low = low.min(vec3(c.x, up, c.y));
                    top = top.max(vec3(c.x + crate::plan::CELL, up, c.y + crate::plan::CELL));
                }
            }
            if low.x < top.x {
                goal(&name.to_string(), low, top);
            }
        }
    }
    for (what, name) in [("attack", "spawn attackers"), ("defend", "spawn defenders")] {
        if let Some(o) = scene.objects.iter().find(|o| o.name.eq_ignore_ascii_case(name)) {
            let p = place(o.pos() - Vec3::Y * o.size[1] * 0.5);
            all += &format!("{what} {:.0} {:.0} {:.0} {:.3}\n", p.x, p.y, p.z, toward(o.rotation[1]));
        }
    }
    all
}

fn letters(rows: &serde_json::Value) -> Vec<Vec<char>> {
    rows.as_array().into_iter().flatten().filter_map(|r| Some(r.as_str()?.chars().collect())).collect()
}

/// The goals of a plan by their letters, and every object whose name begins with `place `, such as "place Market".
fn names(scene: &Scene) -> String {
    let line = |p: Vec3, name: &str| { let p = place(p); format!("{:.0} {:.0} {:.0} {name}\n", p.x, p.y, p.z) };
    let mut all = String::new();
    for o in &scene.objects {
        if let Some(n) = o.name.strip_prefix("place ").or_else(|| o.name.strip_prefix("Place ")) {
            all += &line(o.pos(), n.trim());
        }
        let Some(rows) = o.data.get("plan").map(|p| letters(&p["rows"])) else { continue };
        let (high, wide) = (rows.len() as f32, rows.first().map_or(0, Vec::len) as f32);
        // The map editor keeps names with the row and the place in it.
        for n in o.data["plan"]["names"].as_array().into_iter().flatten() {
            if let (Some(name), Some(y), Some(x)) = (n["name"].as_str(), n["at"][0].as_f64(), n["at"][1].as_f64()) {
                let c = (vec2(x as f32, y as f32) + 0.5 - vec2(wide, high) / 2.0) * crate::plan::CELL;
                all += &line(vec3(c.x, 0.0, c.y), &name.split_whitespace().collect::<Vec<_>>().join(" "));
            }
        }
        for goal in ['A', 'B', 'C'] {
            let cells = || rows.iter().enumerate().flat_map(|(y, r)| r.iter().enumerate().filter(move |(_, k)| **k == goal).map(move |(x, _)| vec2(x as f32, y as f32)));
            let n = cells().count() as f32;
            if n > 0.0 {
                let c = (cells().sum::<Vec2>() / n + 0.5 - vec2(wide, high) / 2.0) * crate::plan::CELL;
                all += &line(vec3(c.x, 0.0, c.y), &goal.to_string());
            }
        }
    }
    all
}

/// One row for each axis, and the place in the last.
fn matrix(turn: Quat, at: Vec3) -> [f32; 16] {
    let m = Mat3::from_quat(turn);
    let row = |v: Vec3, w| [v.x, v.z, v.y, w];
    let rows = [row(m.x_axis, 0.0), row(m.z_axis, 0.0), row(m.y_axis, 0.0), row(at * UNITS, 1.0)];
    std::array::from_fn(|k| rows[k / 4][k % 4])
}

#[cfg(test)]
mod tests {
    use super::*;
    use valengine::maps::file::MapFile;

    #[test]
    fn names_of_places_stand_on_the_map() {
        let mut scene = Scene::default();
        let plan = serde_json::json!({ "rows": ["#A..", "#A..", "...."], "names": [{ "name": "Fish\nMarket", "at": [2, 3] }, { "at": "here" }] });
        scene.add(Object { name: "Plan".into(), shape: Shape::None, data: [("plan".to_string(), plan)].into_iter().collect(), ..Object::default() });
        scene.add(Object { name: "place Gate".into(), position: [1.0, 2.0, 3.0], ..Object::default() });
        let all = names(&scene);
        let at = |x: f32, z: f32| format!("{:.0} {:.0} 0 ", x * UNITS, z * UNITS);
        assert!(all.contains(&(at(6.0, 4.0) + "Fish Market\n")), "{all}");
        assert!(all.contains(&(at(-2.0, -2.0) + "A\n")) && all.contains(" Gate\n") && all.lines().count() == 3, "{all}");
    }

    #[test]
    fn goals_and_starts_are_told() {
        let mut scene = Scene::default();
        let plan = serde_json::json!({ "rows": ["#A..", "#A..", "...."], "heights": ["0200", "0200", "0000"] });
        scene.add(Object { name: "Plan".into(), shape: Shape::None, data: [("plan".to_string(), plan)].into_iter().collect(), ..Object::default() });
        scene.add(Object { name: "goal North".into(), position: [1.0, 1.0, 3.0], size: [4.0, 2.0, 6.0], ..Object::default() });
        scene.add(Object { name: "spawn attackers".into(), position: [5.0, 1.0, 0.0], size: [1.0, 2.0, 1.0], ..Object::default() });
        let said = valengine::rounds::field::Said::read(&sites(&scene));
        let [a, n] = &said.goals[..] else { panic!("{said:?}") };
        // Two places of the plan, two metres up.
        assert!(a.0 == "A" && a.1.z == 200.0 && (a.2.x - a.1.x - crate::plan::CELL * UNITS).abs() < 1.5 && (a.2.y - a.1.y - 2.0 * crate::plan::CELL * UNITS).abs() < 1.5, "{a:?}");
        assert!(n.0 == "North" && (n.1.x, n.1.y, n.1.z) == (-100.0, 0.0, 0.0) && (n.2.x, n.2.y, n.2.z) == (300.0, 600.0, 200.0), "{n:?}");
        assert!(said.defend.is_none() && said.attack.is_some_and(|s| s.feet.x == 500.0 && s.feet.z == 0.0));
    }

    #[test]
    fn a_scene_becomes_a_map() {
        let mut scene = Scene { spawn: [2.0, 0.0, 3.0], ..Scene::default() };
        scene.add(Object { shape: Shape::Box, position: [0.0, -0.5, 0.0], size: [20.0, 1.0, 30.0], solid: true, ..Object::default() });
        for x in [1.0, 4.0] {
            scene.add(Object { shape: Shape::Box, material: Material::Walnut, position: [x, 1.0, -5.0], rotation: [0.0, 90.0, 0.0], size: [1.0, 2.0, 3.0], solid: true, ..Object::default() });
        }
        scene.add(Object { name: "Spawn B".into(), position: [0.0, 1.0, -9.0], size: [1.0, 2.0, 1.0], rotation: [0.0, 180.0, 0.0], visible: false, solid: false, ..Object::default() });
        let paint = |_, _| [0, 1].map(|_| RgbaImage::from_pixel(8, 8, image::Rgba([90, 80, 70, 255])));
        let made = level(&scene, &Library::default(), &paint).unwrap();
        assert!(made.notes.is_empty() && made.air.is_some(), "{:?}", made.notes);
        let bytes = made.map;
        let m = MapFile::read(&bytes).unwrap();
        // Two boxes alike are one shape.
        assert_eq!((m.pieces.len(), m.meshes.len()), (3, 2));
        let [a, b] = [&m.spawn_points[0], &m.spawn_points[1]];
        assert_eq!((a.pos.x, a.pos.y, a.pos.z), (200.0, 300.0, 0.0));
        // The start of a scene looks towards -Z, which is -Y there.
        assert!((a.yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-5 && (b.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((b.pos.y + 900.0).abs() < 0.01 && b.pos.z.abs() < 0.01);
        // A turned box lies where it lies in the scene: three metres along X.
        let (p, q) = (&m.pieces[1], &m.meshes[m.pieces[1].mesh]);
        let wide = q.vertices.iter().map(|v| v.p.x * p.m[0] + v.p.y * p.m[4] + v.p.z * p.m[8] + p.m[12]);
        let (low, high) = wide.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!((low + 50.0).abs() < 0.1 && (high - 250.0).abs() < 0.1, "{low} {high}");
    }
}

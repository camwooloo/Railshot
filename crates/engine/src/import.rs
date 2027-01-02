//! Models from other programs and sites, with their materials: glTF and GLB, FBX, and OBJ.
//!
//! Everything is turned into the engine's own files once, so that levels open quickly afterwards.

use crate::assets::{MAX_TRIANGLES, Model, PartInfo};
use crate::mesh::{Mesh, Vertex};
use crate::rig::{Bone, Clip, LONGEST, Place, RATE, Raw, Rig, Share};
use crate::scene::{Material, Rgb};
use crate::surface::{Channel, PictureSet, Recipe, files_in, open_picture, picture_sets};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use image::RgbaImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const ENDINGS: [&str; 4] = ["glb", "gltf", "fbx", "obj"];

/// How a vertex says which material it has. See `scene.wgsl`.
pub const PART_SURFACE: u32 = 3 << 30;
pub const PART_MIRRORED: u32 = 1 << 29;
pub const PART_NO_UV: u32 = 1 << 28;

#[derive(Default)]
pub struct Piece {
    pub name: String,
    pub material: usize,
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    /// Direction of the picture's right side, and whether it is mirrored.
    pub tangent: Vec<(Vec3, bool)>,
    pub indices: Vec<u32>,
    /// Which joints move each corner, in files with a skeleton or animations.
    pub shares: Vec<Share>,
}

impl Piece {
    /// Many files share one list of corners between all materials. Only keep those that this one needs.
    fn keep_used(&mut self) {
        let mut place = vec![u32::MAX; self.pos.len()];
        let mut used = vec![];
        for i in &mut self.indices {
            let p = &mut place[*i as usize];
            if *p == u32::MAX {
                *p = used.len() as u32;
                used.push(*i as usize);
            }
            *i = *p;
        }
        fn only<T: Copy>(all: &mut Vec<T>, used: &[usize], count: usize) {
            // Lists of another length are worked out anew later.
            *all = if all.len() == count {
                used.iter().map(|i| all[*i]).collect()
            } else {
                vec![]
            };
        }
        let count = self.pos.len();
        only(&mut self.pos, &used, count);
        only(&mut self.normal, &used, count);
        only(&mut self.uv, &used, count);
        only(&mut self.tangent, &used, count);
        only(&mut self.shares, &used, count);
    }
}

/// What one file holds.
type Parts = (Vec<Piece>, Vec<Recipe>, Raw);

/// More bones and longer animations than any character has.
const MOST_BONES: usize = 1024;
const MOST_PLACES: usize = 6_000_000;

pub struct Import {
    pub model: Model,
    /// In the order that the model's vertices number them.
    pub recipes: Vec<Recipe>,
    pub notes: Vec<String>,
}

pub fn read(path: &Path, scale: f32, normals_down: bool) -> Result<Import, String> {
    let ending = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut notes = vec![];
    let (pieces, recipes, mut raw) = match ending.as_str() {
        "glb" | "gltf" => read_gltf(path, &mut notes)?,
        _ => read_fbx(path, normals_down, &mut notes)?,
    };
    raw.tidy(&stem(path));
    let (model, recipes) = build(pieces, recipes, raw, scale)?;
    if let Some(r) = &model.rig {
        notes.push(match r.names()[..] {
            [] => "the model has a skeleton but no animations. Add some from other files with the same bones".into(),
            ref names => format!("animations: {}", names.join(", ")),
        });
    }
    Ok(Import {
        model,
        recipes,
        notes,
    })
}

/// Only the skeleton and the animations of a file, which needs no shape for this.
pub fn read_motion(path: &Path) -> Result<Raw, String> {
    let ending = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut raw = match ending.as_str() {
        "glb" | "gltf" => read_gltf(path, &mut vec![])?.2,
        "fbx" => read_fbx(path, false, &mut vec![])?.2,
        _ => return Err("animations come from GLB, glTF or FBX files".into()),
    };
    raw.tidy(&stem(path));
    if raw.clips.is_empty() {
        Err("there is no animation in this file".into())
    } else {
        Ok(raw)
    }
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// How many poses to keep of an animation, and the time of each.
fn moments(seconds: f32) -> Vec<f32> {
    let last = (seconds * RATE).ceil().max(1.0) as usize;
    (0..=last)
        .map(|i| seconds * i as f32 / last as f32)
        .collect()
}

/// The value between two keys.
fn between(
    times: &[f32],
    values: &[Vec4],
    way: gltf::animation::Interpolation,
    turn: bool,
    t: f32,
) -> Option<Vec4> {
    use gltf::animation::Interpolation as I;
    let cubic = way == I::CubicSpline;
    let value = |i: usize| values.get(if cubic { i * 3 + 1 } else { i }).copied();
    let next = times.partition_point(|k| *k <= t);
    if next == 0 || next == times.len() {
        return value(next.saturating_sub(1));
    }
    let (a, mut b) = (value(next - 1)?, value(next)?);
    let long = times[next] - times[next - 1];
    let k = if long > 0.0 {
        (t - times[next - 1]) / long
    } else {
        1.0
    };
    Some(match way {
        I::Step => a,
        I::Linear => {
            if turn && a.dot(b) < 0.0 {
                b = -b;
            }
            a.lerp(b, k)
        }
        I::CubicSpline => {
            let (out, into) = (
                *values.get((next - 1) * 3 + 2)? * long,
                *values.get(next * 3)? * long,
            );
            let (k2, k3) = (k * k, k * k * k);
            a * (2.0 * k3 - 3.0 * k2 + 1.0)
                + out * (k3 - 2.0 * k2 + k)
                + b * (3.0 * k2 - 2.0 * k3)
                + into * (k3 - k2)
        }
    })
}

/// Lower levels of detail and shapes for collisions lie on top of the real one in many files.
fn is_extra(name: &str) -> bool {
    let n = name.to_uppercase();
    let lod = n.rfind("LOD").and_then(|i| {
        n[i + 3..]
            .trim_start_matches(['_', '-', ' '])
            .chars()
            .next()
    });
    ["UCX_", "UBX_", "USP_", "UCP_"]
        .iter()
        .any(|p| n.starts_with(p))
        || lod.is_some_and(|c| ('1'..='9').contains(&c))
}

fn read_gltf(path: &Path, notes: &mut Vec<String>) -> Result<Parts, String> {
    let (doc, buffers, images) = gltf::import(path).map_err(|e| match e {
        gltf::Error::Validation(_) => format!("this file needs something the engine can't read, such as Draco compression ({e}). Export it without compression"),
        e => e.to_string(),
    })?;
    use gltf::image::Format as F;
    let pictures: Vec<Option<Arc<RgbaImage>>> = images
        .into_iter()
        .map(|p| {
            let (w, h) = (p.width, p.height);
            let any = match p.format {
                F::R8 => image::GrayImage::from_raw(w, h, p.pixels).map(image::DynamicImage::from),
                F::R8G8 => {
                    image::GrayAlphaImage::from_raw(w, h, p.pixels).map(image::DynamicImage::from)
                }
                F::R8G8B8 => {
                    image::RgbImage::from_raw(w, h, p.pixels).map(image::DynamicImage::from)
                }
                F::R8G8B8A8 => {
                    image::RgbaImage::from_raw(w, h, p.pixels).map(image::DynamicImage::from)
                }
                F::R16 => wide(&p.pixels)
                    .and_then(|v| image::ImageBuffer::from_raw(w, h, v))
                    .map(image::DynamicImage::ImageLuma16),
                F::R16G16 => wide(&p.pixels)
                    .and_then(|v| image::ImageBuffer::from_raw(w, h, v))
                    .map(image::DynamicImage::ImageLumaA16),
                F::R16G16B16 => wide(&p.pixels)
                    .and_then(|v| image::ImageBuffer::from_raw(w, h, v))
                    .map(image::DynamicImage::ImageRgb16),
                F::R16G16B16A16 => wide(&p.pixels)
                    .and_then(|v| image::ImageBuffer::from_raw(w, h, v))
                    .map(image::DynamicImage::ImageRgba16),
                _ => None,
            };
            any.map(|a| Arc::new(a.into_rgba8()))
        })
        .collect();
    let picture = |t: gltf::texture::Texture| pictures.get(t.source()?.index()).cloned().flatten();
    let one = |p: Option<Arc<RgbaImage>>, channel, invert| {
        p.map(|picture| Channel {
            picture,
            channel,
            invert,
        })
    };

    let mut recipes = vec![];
    // How the picture is moved and scaled on each material, and which set of positions it uses.
    let mut placing = vec![];
    for m in doc.materials() {
        let pbr = m.pbr_metallic_roughness();
        let mut r = Recipe {
            name: m.name().unwrap_or("material").into(),
            color: pbr.base_color_factor(),
            color_picture: pbr.base_color_texture().and_then(|t| picture(t.texture())),
            normal: m.normal_texture().and_then(|t| picture(t.texture())),
            normal_strength: m.normal_texture().map_or(1.0, |t| t.scale()),
            roughness: pbr.roughness_factor(),
            metal: pbr.metallic_factor(),
            shade: one(
                m.occlusion_texture().and_then(|t| picture(t.texture())),
                0,
                false,
            ),
            glow: m
                .emissive_factor()
                .map(|v| v * m.emissive_strength().unwrap_or(1.0)),
            glow_picture: m.emissive_texture().and_then(|t| picture(t.texture())),
            cutout: m.alpha_mode() == gltf::material::AlphaMode::Mask,
            cutoff: m.alpha_cutoff().unwrap_or(0.5),
            ..Default::default()
        };
        if let Some(p) = pbr
            .metallic_roughness_texture()
            .and_then(|t| picture(t.texture()))
        {
            (r.rough_picture, r.metal_picture) =
                (one(Some(p.clone()), 1, false), one(Some(p), 2, false));
        }
        let mut place = pbr
            .base_color_texture()
            .or(pbr.metallic_roughness_texture());
        if let Some(old) = m.pbr_specular_glossiness() {
            // The older way to describe materials. Close enough for everything but bare metal.
            r.color = old.diffuse_factor();
            r.color_picture = old.diffuse_texture().and_then(|t| picture(t.texture()));
            r.rough_picture = one(
                old.specular_glossiness_texture()
                    .and_then(|t| picture(t.texture())),
                3,
                true,
            );
            r.roughness = if r.rough_picture.is_some() {
                1.0
            } else {
                1.0 - old.glossiness_factor()
            };
            r.metal = 0.0;
            place = old.diffuse_texture();
        }
        if m.alpha_mode() == gltf::material::AlphaMode::Blend {
            let holes = r
                .color_picture
                .as_ref()
                .is_some_and(|p| p.pixels().any(|p| p[3] < 100));
            r.cutout = holes;
            notes.push(format!(
                "'{}' is see-through, which is drawn {} for now",
                r.name,
                if holes { "with cut-out parts" } else { "solid" }
            ));
        }
        placing.push(place.map_or((0, None), |t| {
            let transform = t.texture_transform();
            let set = transform
                .as_ref()
                .and_then(|x| x.tex_coord())
                .unwrap_or(t.tex_coord());
            (
                set,
                transform.map(|x| (Vec2::from(x.offset()), x.rotation(), Vec2::from(x.scale()))),
            )
        }));
        recipes.push(r);
    }
    let mut pieces = vec![];
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or("the file has no scene")?;
    // Every node is a bone, because each of them can be moved.
    let mut raw = Raw::default();
    let mut bone_of: HashMap<usize, usize> = HashMap::new();
    let mut nodes = vec![];
    let mut open: Vec<(gltf::Node, Option<u16>, Mat4, bool)> = scene
        .nodes()
        .map(|n| (n, None, Mat4::IDENTITY, false))
        .collect();
    while let Some((node, parent, above, extra)) = open.pop() {
        let name = node.name().unwrap_or("part").to_string();
        let extra = extra || is_extra(&name);
        let m = above * Mat4::from_cols_array_2d(&node.transform().matrix());
        let bone = raw.bones.len();
        bone_of.insert(node.index(), bone);
        let (at, turn, size) = node.transform().decomposed();
        raw.rest.push(Place::new(
            at.into(),
            Quat::from_array(turn).normalize(),
            size.into(),
        ));
        raw.bones.push(Bone {
            name: name.clone(),
            parent,
        });
        open.extend(
            node.children()
                .map(|c| (c, Some(bone.min(u16::MAX as usize) as u16), m, extra)),
        );
        if !extra {
            nodes.push((node, name, bone, m));
        }
    }
    let has_skin = nodes.iter().any(|n| n.0.skin().is_some());
    let moves = doc.animations().next().is_some();
    let rigged = (has_skin || moves) && raw.bones.len() <= MOST_BONES;
    if (has_skin || moves) && !rigged {
        notes.push(format!("the file has {} moving parts, more than the {MOST_BONES} that can be animated, so the model stands still", raw.bones.len()));
    }
    let world = raw.globals();
    let mut plain = None;
    for (node, name, bone, m) in nodes {
        let Some(mesh) = node.mesh() else { continue };
        // A shape with a skin is placed by its bones, and not by where its node is.
        let skin = node.skin().and_then(|s| {
            let from: Vec<Mat4> = s
                .reader(|b| buffers.get(b.index()).map(|d| &d.0[..]))
                .read_inverse_bind_matrices()
                .map_or(vec![], |i| {
                    i.map(|m| Mat4::from_cols_array_2d(&m)).collect()
                });
            let all: Option<Vec<(usize, Mat4)>> = s
                .joints()
                .enumerate()
                .map(|(i, j)| {
                    Some((
                        *bone_of.get(&j.index())?,
                        from.get(i).copied().unwrap_or(Mat4::IDENTITY),
                    ))
                })
                .collect();
            all.filter(|a| !a.is_empty())
        });
        let m = skin.as_ref().map_or(m, |s| world[s[0].0] * s[0].1);
        let back = m.inverse();
        let mut joints = vec![];
        if rigged && back.is_finite() {
            joints = match &skin {
                Some(s) => s
                    .iter()
                    .map(|(b, from)| raw.joint(*b, *from * back))
                    .collect(),
                None => vec![raw.joint(bone, back)],
            };
        } else if rigged {
            continue;
        }
        for p in mesh.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = p.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
            let Some(pos) = reader.read_positions() else {
                continue;
            };
            let pos: Vec<Vec3> = pos.map(|v| m.transform_point3(v.into())).collect();
            let shares: Vec<Share> = if joints.is_empty() {
                vec![]
            } else {
                let mut all: Vec<Vec<(u16, f32)>> = vec![vec![]; pos.len()];
                for set in (0..4).take_while(|_| skin.is_some()) {
                    let (Some(j), Some(w)) = (reader.read_joints(set), reader.read_weights(set))
                    else {
                        break;
                    };
                    for ((to, j), w) in all.iter_mut().zip(j.into_u16()).zip(w.into_f32()) {
                        to.extend(
                            j.iter()
                                .zip(w)
                                .filter_map(|(j, w)| Some((*joints.get(*j as usize)?, w))),
                        );
                    }
                }
                all.into_iter()
                    .map(|a| {
                        if a.iter().any(|w| w.1 > 0.0) {
                            Share::new(a)
                        } else {
                            Share::new(vec![(joints[0], 1.0)])
                        }
                    })
                    .collect()
            };
            let nm = m.inverse().transpose();
            let material = p.material().index().unwrap_or_else(|| {
                *plain.get_or_insert_with(|| {
                    recipes.push(Recipe {
                        name: "plain".into(),
                        color: [0.8, 0.8, 0.8, 1.0],
                        ..Default::default()
                    });
                    placing.push((0, None));
                    recipes.len() - 1
                })
            });
            let (set, transform) = &placing[material];
            let uv: Vec<Vec2> = reader.read_tex_coords(*set).map_or(vec![], |t| {
                t.into_f32()
                    .map(|v| {
                        let v = Vec2::from(v);
                        transform.map_or(v, |(offset, turn, scale)| {
                            let v = v * scale;
                            offset
                                + Vec2::new(
                                    v.x * turn.cos() + v.y * turn.sin(),
                                    -v.x * turn.sin() + v.y * turn.cos(),
                                )
                        })
                    })
                    .collect()
            });
            let flipped = m.determinant() < 0.0;
            let mut indices: Vec<u32> = reader.read_indices().map_or_else(
                || (0..pos.len() as u32).collect(),
                |i| i.into_u32().collect(),
            );
            if flipped {
                indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            pieces.push(Piece {
                name: name.clone(),
                material,
                normal: reader.read_normals().map_or(vec![], |n| {
                    n.map(|v| nm.transform_vector3(v.into()).normalize_or_zero())
                        .collect()
                }),
                tangent: reader
                    .read_tangents()
                    .filter(|_| transform.is_none())
                    .map_or(vec![], |t| {
                        t.map(|t| {
                            (
                                m.transform_vector3(Vec3::new(t[0], t[1], t[2]))
                                    .normalize_or_zero(),
                                (t[3] < 0.0) != flipped,
                            )
                        })
                        .collect()
                    }),
                pos,
                uv,
                indices,
                shares,
            });
        }
    }
    if rigged {
        raw.skin = has_skin;
        gltf_clips(&doc, &buffers, &bone_of, &mut raw, notes);
    } else {
        raw = Raw::default();
    }
    Ok((pieces, recipes, raw))
}

fn gltf_clips(
    doc: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    bone_of: &HashMap<usize, usize>,
    raw: &mut Raw,
    notes: &mut Vec<String>,
) {
    use gltf::animation::util::ReadOutputs as O;
    let (mut faces, mut total) = (false, 0);
    for a in doc.animations() {
        let mut tracks = vec![];
        for c in a.channels() {
            let reader = c.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
            let (Some(times), Some(values)) = (reader.read_inputs(), reader.read_outputs()) else {
                continue;
            };
            let times: Vec<f32> = times.collect();
            let (kind, values): (u8, Vec<Vec4>) = match values {
                O::Translations(v) => (0, v.map(|v| Vec3::from(v).extend(0.0)).collect()),
                O::Rotations(v) => (1, v.into_f32().map(Vec4::from).collect()),
                O::Scales(v) => (2, v.map(|v| Vec3::from(v).extend(0.0)).collect()),
                O::MorphTargetWeights(_) => {
                    faces = true;
                    continue;
                }
            };
            if let Some(bone) = bone_of
                .get(&c.target().node().index())
                .filter(|_| !times.is_empty())
            {
                tracks.push((*bone, kind, times, values, c.sampler().interpolation()));
            }
        }
        let start = tracks.iter().map(|t| t.2[0]).fold(f32::INFINITY, f32::min);
        let end = tracks
            .iter()
            .filter_map(|t| t.2.last())
            .copied()
            .fold(0.0, f32::max);
        let seconds = (end - start).min(LONGEST);
        if !(seconds > 0.01) {
            continue;
        }
        let times = moments(seconds);
        total += times.len() * raw.bones.len();
        if total > MOST_PLACES {
            notes.push("there are more animations than fit, so the last ones are left out".into());
            break;
        }
        let mut places = Vec::with_capacity(times.len() * raw.bones.len());
        for t in times {
            let from = places.len();
            places.extend_from_slice(&raw.rest);
            for (bone, kind, keys, values, way) in &tracks {
                let Some(v) =
                    between(keys, values, *way, *kind == 1, start + t).filter(|v| v.is_finite())
                else {
                    continue;
                };
                let p: &mut Place = &mut places[from + bone];
                match kind {
                    0 => p.at = v.truncate(),
                    1 => p.turn = v.normalize_or(Vec4::W).to_array(),
                    _ => p.size = v.truncate(),
                }
            }
        }
        raw.clips.push(Clip {
            name: a.name().unwrap_or("").into(),
            seconds,
            speed: 0.0,
            places,
        });
    }
    if faces {
        notes.push(
            "the animation of faces and other changing shapes is not supported yet. Bones are"
                .into(),
        );
    }
}

fn wide(bytes: &[u8]) -> Option<Vec<u16>> {
    Some(
        bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect(),
    )
}

fn read_fbx(path: &Path, normals_down: bool, notes: &mut Vec<String>) -> Result<Parts, String> {
    let name = path
        .to_str()
        .ok_or("the path has letters that can't be read")?;
    let scene = ufbx::load_file(
        name,
        ufbx::LoadOpts {
            target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
            target_unit_meters: 1.0,
            obj_search_mtl_by_filename: true,
            ignore_animation: false,
            inherit_mode_handling: ufbx::InheritModeHandling::HelperNodes,
            generate_missing_normals: true,
            load_external_files: true,
            ignore_missing_external_files: true,
            ..Default::default()
        },
    )
    .map_err(|e| format!("the file can't be read: {}", e.description))?;

    // Files name their pictures by where they were on the maker's computer. Look for them near the model.
    let folder = path.parent().unwrap_or(Path::new("."));
    let near: HashMap<String, PathBuf> = files_in(folder)
        .into_iter()
        .filter_map(|f| Some((f.file_name()?.to_str()?.to_lowercase(), f)))
        .collect();
    let mut known: HashMap<u32, Option<Arc<RgbaImage>>> = HashMap::new();
    let mut missing = vec![];
    let mut picture = |map: &ufbx::MaterialMap| -> Option<Arc<RgbaImage>> {
        let t = map.texture.as_ref().filter(|_| map.texture_enabled)?;
        let t = t.file_textures.iter().next().unwrap_or(t);
        known
            .entry(t.element.element_id)
            .or_insert_with(|| {
                if t.content.len() > 0 {
                    return image::load_from_memory(&t.content)
                        .ok()
                        .map(|p| Arc::new(p.into_rgba8()));
                }
                let file = t
                    .filename
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                let found = near
                    .get(&file)
                    .and_then(|f| open_picture(f).ok())
                    .map(Arc::new);
                if found.is_none() && !file.is_empty() {
                    missing.push(file);
                }
                found
            })
            .clone()
    };
    let one = |p: Option<Arc<RgbaImage>>, channel, invert| {
        p.map(|picture| Channel {
            picture,
            channel,
            invert,
        })
    };
    let mut recipes: Vec<Recipe> = vec![];
    for m in &scene.materials {
        let p = &m.pbr;
        let number = |map: &ufbx::MaterialMap, usual: f32| {
            if map.has_value {
                map.value_vec4.x as f32
            } else {
                usual
            }
        };
        let base = picture(&p.base_color);
        let strength = number(&p.base_factor, 1.0);
        let c = &p.base_color.value_vec4;
        let color = if base.is_some() || !p.base_color.has_value {
            [1.0; 4]
        } else {
            [
                c.x as f32 * strength,
                c.y as f32 * strength,
                c.z as f32 * strength,
                1.0,
            ]
        };
        let gloss = m.features.roughness_as_glossiness.enabled;
        let rough = picture(&p.roughness)
            .map(|x| (x, gloss))
            .or_else(|| picture(&p.glossiness).map(|x| (x, true)));
        let metal = picture(&p.metalness);
        let e = &p.emission_color.value_vec4;
        let light = number(&p.emission_factor, 1.0);
        let glow_picture = picture(&p.emission_color);
        let opacity = picture(&p.opacity);
        recipes.push(Recipe {
            name: m.element.name.to_string(),
            color,
            normal: picture(&p.normal_map),
            normal_down: normals_down,
            roughness: if rough.is_some() {
                1.0
            } else {
                number(&p.roughness, 0.7).clamp(0.08, 1.0)
            },
            rough_picture: rough.and_then(|(x, invert)| one(Some(x), 0, invert)),
            metal: if metal.is_some() {
                1.0
            } else {
                number(&p.metalness, 0.0)
            },
            metal_picture: one(metal, 0, false),
            shade: one(picture(&p.ambient_occlusion), 0, false),
            glow: if glow_picture.is_some() {
                [light.max(0.0); 3]
            } else {
                [e.x, e.y, e.z].map(|v| (v as f32 * light).max(0.0))
            },
            glow_picture,
            cutout: opacity.is_some()
                || base
                    .as_ref()
                    .is_some_and(|b| b.pixels().any(|p| p[3] < 100)),
            // Pictures with their own transparency keep it there. Others are grey.
            opacity: opacity.map(|picture| {
                let own = picture.pixels().any(|p| p[3] < 250);
                Channel {
                    picture,
                    channel: if own { 3 } else { 0 },
                    invert: false,
                }
            }),
            color_picture: base,
            ..Default::default()
        });
    }
    if !missing.is_empty() {
        missing.sort();
        missing.dedup();
        notes.push(format!(
            "these pictures were not found near the model: {}",
            missing.join(", ")
        ));
    }
    // Many files from sites come without any link to the pictures beside them. Match them by name.
    let sets: Vec<PictureSet> = picture_sets(folder)
        .into_iter()
        .filter(PictureSet::has_color)
        .collect();
    let simple = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
    };
    let count = recipes.len();
    for r in recipes.iter_mut().filter(|r| r.color_picture.is_none()) {
        let own = simple(r.name.trim_start_matches("M_").trim_start_matches("MI_"));
        let by_name = sets.iter().find(|s| {
            let set = simple(s.name.trim_start_matches("t_"));
            !own.is_empty() && !set.is_empty() && (set.contains(&own) || own.contains(&set))
        });
        if let Some(set) = by_name.or(sets.first().filter(|_| count == 1 && sets.len() == 1)) {
            notes.push(format!(
                "'{}' uses the pictures called '{}'",
                r.name, set.name
            ));
            *r = Recipe {
                name: std::mem::take(&mut r.name),
                ..set.recipe(normals_down)?
            };
        }
    }

    let mut pieces = vec![];
    let mut plain = None;
    let whole = |m: &ufbx::Matrix| {
        let c = [
            m.m00, m.m10, m.m20, 0.0, m.m01, m.m11, m.m21, 0.0, m.m02, m.m12, m.m22, 0.0, m.m03,
            m.m13, m.m23, 1.0,
        ];
        Mat4::from_cols_array(&c.map(|v| v as f32))
    };
    let place = |t: ufbx::Transform| {
        let (a, r, s) = (t.translation, t.rotation, t.scale);
        let turn = Quat::from_xyzw(r.x as f32, r.y as f32, r.z as f32, r.w as f32).normalize();
        Place::new(
            Vec3::new(a.x as f32, a.y as f32, a.z as f32),
            turn,
            Vec3::new(s.x as f32, s.y as f32, s.z as f32),
        )
    };
    let has_skin = scene
        .nodes
        .iter()
        .any(|n| n.mesh.as_ref().is_some_and(|m| m.skin_deformers.len() > 0));
    let many = scene.nodes.len();
    let mut raw = Raw::default();
    let animated = scene.anim_stacks.iter().any(|s| s.time_end > s.time_begin);
    let rigged = (has_skin || animated) && many <= MOST_BONES;
    raw.skin = has_skin;
    if rigged {
        for n in &scene.nodes {
            raw.bones.push(Bone {
                name: n.element.name.to_string(),
                parent: n.parent.as_ref().map(|p| p.element.typed_id as u16),
            });
            raw.rest.push(place(ufbx::Transform {
                translation: n.local_transform.translation,
                rotation: n.local_transform.rotation,
                scale: n.local_transform.scale,
            }));
        }
        let mut total = 0;
        for s in &scene.anim_stacks {
            let seconds = ((s.time_end - s.time_begin) as f32).min(LONGEST);
            if !(seconds > 0.01) {
                continue;
            }
            let times = moments(seconds);
            total += times.len() * many;
            if total > MOST_PLACES {
                notes.push(
                    "there are more animations than fit, so the last ones are left out".into(),
                );
                break;
            }
            let places = times
                .iter()
                .flat_map(|t| {
                    scene.nodes.iter().map(|n| {
                        place(ufbx::evaluate_transform(
                            &s.anim,
                            n,
                            s.time_begin + *t as f64,
                        ))
                    })
                })
                .collect();
            raw.clips.push(Clip {
                name: s.element.name.to_string(),
                seconds,
                speed: 0.0,
                places,
            });
        }
    } else if has_skin || animated {
        notes.push(format!("the file has {many} moving parts, more than the {MOST_BONES} that can be animated, so the model stands still"));
    }
    for node in &scene.nodes {
        let Some(mesh) = &node.mesh else { continue };
        let mut above = node.parent.as_ref();
        let mut extra = is_extra(&node.element.name);
        while let Some(n) = above {
            extra |= is_extra(&n.element.name);
            above = n.parent.as_ref();
        }
        if extra || !node.visible {
            continue;
        }
        // A shape with a skin is placed by its bones, and not by where its node is.
        let skin = mesh.skin_deformers.iter().next().filter(|_| rigged);
        let first = skin.and_then(|s| {
            s.clusters.iter().find_map(|c| {
                Some(ufbx::matrix_mul(
                    &c.bone_node.as_ref()?.node_to_world,
                    &c.geometry_to_bone,
                ))
            })
        });
        let m = first.as_ref().unwrap_or(&node.geometry_to_world);
        let back = whole(m).inverse();
        if rigged && !back.is_finite() {
            continue;
        }
        let own = if rigged {
            raw.joint(
                node.element.typed_id as usize,
                whole(&node.node_to_world).inverse(),
            )
        } else {
            0
        };
        let joints: Vec<Option<u16>> = skin.map_or(vec![], |s| {
            s.clusters
                .iter()
                .map(|c| {
                    Some(raw.joint(
                        c.bone_node.as_ref()?.element.typed_id as usize,
                        whole(&c.geometry_to_bone) * back,
                    ))
                })
                .collect()
        });
        let share = |corner: usize| {
            let all = skin.and_then(|s| {
                let v = s.vertices.as_ref().get(corner)?;
                let from = v.weight_begin as usize;
                let list = s
                    .weights
                    .as_ref()
                    .get(from..from + v.num_weights as usize)?;
                Some(
                    list.iter()
                        .filter_map(|w| {
                            Some(((*joints.get(w.cluster_index as usize)?)?, w.weight as f32))
                        })
                        .collect::<Vec<_>>(),
                )
            });
            // Corners without a bone go along with the first one, so that they stay with the body.
            let usual = joints.iter().flatten().next().copied().unwrap_or(own);
            Share::new(
                all.filter(|a| a.iter().any(|w| w.1 > 0.0))
                    .unwrap_or(vec![(usual, 1.0)]),
            )
        };
        let nm = ufbx::matrix_for_normals(m);
        let flipped = ufbx::matrix_determinant(m) < 0.0;
        let v3 = |v: ufbx::Vec3| Vec3::new(v.x as f32, v.y as f32, v.z as f32);
        let mut triangles = vec![0u32; mesh.max_face_triangles * 3];
        for (i, part) in mesh
            .material_parts
            .iter()
            .enumerate()
            .filter(|p| p.1.num_triangles > 0)
        {
            let list = if node.materials.len() > 0 {
                &node.materials
            } else {
                &mesh.materials
            };
            let material = list
                .as_ref()
                .get(i)
                .map(|m| m.element.typed_id as usize)
                .filter(|i| *i < recipes.len());
            let material = material.unwrap_or_else(|| {
                *plain.get_or_insert_with(|| {
                    recipes.push(Recipe {
                        name: "plain".into(),
                        color: [0.8, 0.8, 0.8, 1.0],
                        ..Default::default()
                    });
                    recipes.len() - 1
                })
            });
            let mut piece = Piece {
                name: node.element.name.to_string(),
                material,
                ..Default::default()
            };
            let mut seen: HashMap<[u32; 3], u32> = HashMap::new();
            for f in &part.face_indices {
                let n = mesh.triangulate_face(&mut triangles, mesh.faces[*f as usize]) as usize;
                for corner in triangles[..n * 3].chunks_exact(3) {
                    let corner = if flipped {
                        [corner[0], corner[2], corner[1]]
                    } else {
                        [corner[0], corner[1], corner[2]]
                    };
                    for i in corner.map(|i| i as usize) {
                        let has_uv = mesh.vertex_uv.exists;
                        let key = [
                            mesh.vertex_position.indices[i],
                            if mesh.vertex_normal.exists {
                                mesh.vertex_normal.indices[i]
                            } else {
                                0
                            },
                            if has_uv { mesh.vertex_uv.indices[i] } else { 0 },
                        ];
                        let index = *seen.entry(key).or_insert_with(|| {
                            piece
                                .pos
                                .push(v3(ufbx::transform_position(m, mesh.vertex_position[i])));
                            if rigged {
                                piece.shares.push(share(key[0] as usize));
                            }
                            if mesh.vertex_normal.exists {
                                piece.normal.push(
                                    v3(ufbx::transform_direction(&nm, mesh.vertex_normal[i]))
                                        .normalize_or_zero(),
                                );
                            }
                            if has_uv {
                                let t = mesh.vertex_uv[i];
                                piece.uv.push(Vec2::new(t.x as f32, 1.0 - t.y as f32));
                            }
                            piece.pos.len() as u32 - 1
                        });
                        piece.indices.push(index);
                    }
                }
            }
            pieces.push(piece);
        }
    }
    Ok((pieces, recipes, raw))
}

/// Put all pieces into one mesh that fits a cube of one metre, like the basic shapes.
pub fn build(
    mut pieces: Vec<Piece>,
    recipes: Vec<Recipe>,
    raw: Raw,
    scale: f32,
) -> Result<(Model, Vec<Recipe>), String> {
    pieces.retain(|p| p.indices.len() > 2);
    if pieces.iter().map(|p| p.indices.len() / 3).sum::<usize>() > MAX_TRIANGLES {
        return Err("the model has more than 4 million triangles".into());
    }
    for p in &mut pieces {
        p.indices.truncate(p.indices.len() / 3 * 3);
        if p.indices.iter().any(|i| *i as usize >= p.pos.len())
            || p.pos.iter().any(|v| !v.is_finite())
        {
            return Err("the shape data is damaged".into());
        }
        for v in &mut p.pos {
            *v *= scale;
        }
        p.keep_used();
    }
    let points = || {
        pieces
            .iter()
            .flat_map(|p| p.indices.iter().map(|i| p.pos[*i as usize]))
    };
    let low = points().fold(Vec3::INFINITY, Vec3::min);
    let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
    if !low.is_finite() {
        return Err("the model has no surfaces".into());
    }
    let size = (high - low).max(Vec3::splat(0.005));
    if size.max_element() > 10_000.0 {
        return Err(format!(
            "the model is {:.0} m large. Give a smaller scale, such as 0.01",
            size.max_element()
        ));
    }
    let centre = (low + high) * 0.5;

    // Only materials that something is made of.
    let mut used: Vec<usize> = pieces.iter().map(|p| p.material).collect();
    used.sort();
    used.dedup();
    let mut mesh = Mesh::default();
    let mut shares = vec![];
    let mut parts: Vec<PartInfo> = vec![];
    pieces.sort_by_key(|p| p.material);
    for p in &mut pieces {
        fill(p);
        shares.append(&mut p.shares);
        let material = used.iter().position(|u| *u == p.material).unwrap_or(0) as u32;
        let from = mesh.indices.len() as u32;
        let start = mesh.vertices.len() as u32;
        let has_uv = !p.uv.is_empty();
        for i in 0..p.pos.len() {
            let (tangent, mirrored) = p.tangent[i];
            let mut part = PART_SURFACE | material;
            if mirrored {
                part |= PART_MIRRORED;
            }
            let local = (p.pos[i] - centre) / size;
            let mut uv = p.uv.get(i).copied().unwrap_or_default();
            // Directions are stored for the scaled shape. The shader undoes the scale.
            let mut along = (tangent / size).normalize_or(Vec3::X);
            if !has_uv {
                part |= PART_NO_UV;
                let n = p.normal[i];
                along = crate::mesh::tangent_for(n.normalize_or(Vec3::Y));
                uv = Vec2::new(local.dot(along), local.dot(n.cross(along)));
            }
            mesh.vertices.push(Vertex {
                pos: local.to_array(),
                normal: (p.normal[i] * size).normalize_or(Vec3::Y).to_array(),
                tangent: along.to_array(),
                uv: uv.to_array(),
                part,
            });
        }
        mesh.indices.extend(p.indices.iter().map(|i| i + start));
        let to = mesh.indices.len() as u32;
        match mesh.groups.last_mut() {
            Some((range, m)) if *m == material as usize => range.end = to,
            _ => mesh.groups.push((from..to, material as usize)),
        }
        let r = &recipes[p.material];
        parts.push(PartInfo {
            name: std::mem::take(&mut p.name),
            material: r.name.clone(),
            surface: Material::Plain,
            color: r.color_picture.is_none().then(|| {
                let c = glam::Vec3::new(r.color[0], r.color[1], r.color[2]);
                Rgb::from_linear(c)
            }),
            triangles: p.indices.len() / 3,
        });
    }
    let recipes = used.iter().map(|u| recipes[*u].clone()).collect();
    let rig = ((raw.skin || !raw.clips.is_empty())
        && !raw.joints.is_empty()
        && shares.len() == mesh.vertices.len())
    .then(|| {
        let mut rig = Rig::new(
            raw,
            Mat4::from_translation(-centre) * Mat4::from_scale(Vec3::splat(scale)),
            shares,
        );
        rig.measure(&corners(&mesh), size);
        Arc::new(rig)
    });
    Ok((
        Model {
            mesh,
            size,
            parts,
            surfaces: vec![],
            centre: Vec3::ZERO,
            lamps: vec![],
            rig,
            drawing: None,
        },
        recipes,
    ))
}

pub fn corners(mesh: &Mesh) -> Vec<Vec3> {
    mesh.vertices.iter().map(|v| v.pos.into()).collect()
}

/// Work out normals and the direction of the picture where the file leaves them out.
fn fill(p: &mut Piece) {
    let n = p.pos.len();
    if p.normal.len() != n || p.normal.iter().any(|v| *v == Vec3::ZERO) {
        let mut sum = vec![Vec3::ZERO; n];
        for t in p.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
            let face = (p.pos[b] - p.pos[a]).cross(p.pos[c] - p.pos[a]);
            for i in [a, b, c] {
                sum[i] += face;
            }
        }
        p.normal = sum.into_iter().map(|v| v.normalize_or(Vec3::Y)).collect();
    }
    if p.uv.len() != n || p.uv.iter().any(|v| !v.is_finite()) {
        p.uv.clear();
    }
    if p.tangent.len() == n
        && p.tangent
            .iter()
            .all(|t| t.0 != Vec3::ZERO && t.0.is_finite())
    {
        return;
    }
    let mut along = vec![(Vec3::ZERO, Vec3::ZERO); n];
    if !p.uv.is_empty() {
        for t in p.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
            let (e1, e2) = (p.pos[b] - p.pos[a], p.pos[c] - p.pos[a]);
            let (u1, u2) = (p.uv[b] - p.uv[a], p.uv[c] - p.uv[a]);
            let area = u1.x * u2.y - u2.x * u1.y;
            if area.abs() < 1e-12 {
                continue;
            }
            let right = (e1 * u2.y - e2 * u1.y) * area.signum();
            // Pictures are stored from the top down, so up is against v.
            let up = (e1 * u2.x - e2 * u1.x) * area.signum();
            for i in [a, b, c] {
                along[i].0 += right;
                along[i].1 += up;
            }
        }
    }
    p.tangent = along
        .iter()
        .zip(&p.normal)
        .map(|((right, up), n)| {
            let t = (*right - *n * n.dot(*right)).normalize_or_zero();
            if t == Vec3::ZERO {
                (n.any_orthonormal_vector(), false)
            } else {
                (t, n.cross(t).dot(*up) < 0.0)
            }
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("railshot-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        f
    }

    #[test]
    fn leaves_out_lower_detail_and_collision_shapes() {
        for (name, extra) in [
            ("Rock_LOD0", false),
            ("Rock_LOD1", true),
            ("rock_lod_3", true),
            ("UCX_Rock", true),
            ("Lodge", false),
            ("Melody2", false),
        ] {
            assert_eq!(is_extra(name), extra, "{name}");
        }
    }

    #[test]
    fn reads_an_obj_with_pictures_found_by_name() {
        let f = folder("obj");
        std::fs::write(f.join("sign.obj"), "mtllib sign.mtl\no Sign\nv 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl Board\nf 1/1 2/2 3/3 4/4\n").unwrap();
        std::fs::write(f.join("sign.mtl"), "newmtl Board\nKd 0.5 0.5 0.5\n").unwrap();
        RgbaImage::from_pixel(8, 8, image::Rgba([200, 10, 10, 255]))
            .save(f.join("Board_BaseColor.png"))
            .unwrap();
        RgbaImage::from_pixel(8, 8, image::Rgba([90, 90, 90, 255]))
            .save(f.join("Board_Roughness.png"))
            .unwrap();
        let i = read(&f.join("sign.obj"), 1.0, false).unwrap();
        assert!(
            (i.model.size - Vec3::new(2.0, 1.0, 0.005)).length() < 1e-4,
            "{:?}",
            i.model.size
        );
        assert_eq!(i.model.mesh.indices.len(), 6);
        assert_eq!(i.recipes.len(), 1);
        assert!(i.recipes[0].color_picture.is_some() && i.recipes[0].rough_picture.is_some());
        // The bottom left corner shows the bottom left of the picture, which is stored from the top.
        let v = i
            .model
            .mesh
            .vertices
            .iter()
            .find(|v| v.pos[0] < 0.0 && v.pos[1] < 0.0)
            .unwrap();
        assert_eq!(v.uv, [0.0, 1.0]);
        assert!(v.tangent[0] > 0.99 && v.part & PART_MIRRORED == 0);
        let _ = std::fs::remove_dir_all(f);
    }

    #[test]
    fn reads_a_gltf_with_materials() {
        let f = folder("gltf");
        let mut bytes: Vec<u8> = vec![];
        for v in [[0f32, 0., 0.], [1., 0., 0.], [0., 2., 0.]] {
            bytes.extend(bytemuck::cast_slice(&v));
        }
        std::fs::write(f.join("a.bin"), &bytes).unwrap();
        let text = serde_json::json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
            "nodes": [{"name": "Tile", "mesh": 0, "scale": [2, 1, 1]}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
            "materials": [{"name": "Brass", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.5, 0.1, 1], "metallicFactor": 1, "roughnessFactor": 0.3}}],
            "buffers": [{"uri": "a.bin", "byteLength": 36}], "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 2, 0]}],
        });
        std::fs::write(f.join("a.gltf"), text.to_string()).unwrap();
        let i = read(&f.join("a.gltf"), 0.5, false).unwrap();
        assert!(
            (i.model.size - Vec3::new(1.0, 1.0, 0.005)).length() < 1e-4,
            "{:?}",
            i.model.size
        );
        let s = i.recipes[0].cook();
        assert!(s.color.is_none() && s.info.metal == 1.0 && (s.info.roughness - 0.3).abs() < 1e-6);
        assert_ne!(i.model.mesh.vertices[0].part & PART_NO_UV, 0);
        let _ = std::fs::remove_dir_all(f);
    }

    /// The strip is two metres high, and its upper half bends to the left around its middle.
    fn check_bend(i: &Import, way: &str) {
        let (m, r) = (&i.model, i.model.rig.as_ref().expect(way));
        assert!(
            (m.size - Vec3::new(0.2, 2.0, 0.005)).length() < 1e-3,
            "{way}: {:?}",
            m.size
        );
        assert_eq!(r.names(), ["Bend"], "{way}");
        let c = &r.clips[0];
        assert!((c.seconds - 1.0).abs() < 1e-3, "{way}: {}", c.seconds);
        let n = r.bones.len();
        let at = |pose: &[Place], corner: usize| {
            r.moved(
                &r.figure(pose),
                corner,
                Vec3::from(m.mesh.vertices[corner].pos) * m.size,
            ) + Vec3::Y
        };
        for corner in 0..4 {
            let rest = Vec3::from(m.mesh.vertices[corner].pos) * m.size + Vec3::Y;
            for still in [&r.rest[..], &c.places[..n]] {
                assert!(
                    at(still, corner).distance(rest) < 1e-3,
                    "{way}: {rest} went to {}",
                    at(still, corner)
                );
            }
            let bent = at(&c.places[c.places.len() - n..], corner);
            let expected = if rest.y > 1.0 {
                Vec3::new(-1.0, 1.0 + rest.x, 0.0)
            } else {
                rest
            };
            assert!(
                bent.distance(expected) < 1e-3,
                "{way}: {rest} went to {bent}, not {expected}"
            );
        }
        assert!(
            r.reach.x > 4.9,
            "{way}: bent, it reaches further: {}",
            r.reach
        );
    }

    #[test]
    fn reads_skeletons_and_their_animations() {
        let f = folder("bend");
        std::fs::write(f.join("bend.fbx"), include_str!("../tests/bend.fbx")).unwrap();
        let fbx = read(&f.join("bend.fbx"), 1.0, false).unwrap();
        check_bend(&fbx, "fbx");

        // The same in a glTF, where a node above the bones makes everything half as large.
        let mut b: Vec<u8> = vec![];
        let mut views = vec![];
        let mut put = |bytes: &[u8]| {
            views.push(
                serde_json::json!({"buffer": 0, "byteOffset": b.len(), "byteLength": bytes.len()}),
            );
            b.extend(bytes);
        };
        put(bytemuck::cast_slice(&[
            [-0.1f32, 0., 0.],
            [0.1, 0., 0.],
            [0.1, 2., 0.],
            [-0.1, 2., 0.],
        ]));
        put(bytemuck::cast_slice(&[0u16, 1, 2, 0, 2, 3]));
        put(&[[0u8, 0, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0]].concat());
        put(bytemuck::cast_slice(&[[1f32, 0., 0., 0.]; 4]));
        let twice = Mat4::from_scale(Vec3::splat(2.0));
        put(bytemuck::cast_slice(&[
            twice.to_cols_array(),
            (Mat4::from_translation(Vec3::Y * -2.0) * twice).to_cols_array(),
        ]));
        put(bytemuck::cast_slice(&[0.5f32, 1.5]));
        put(bytemuck::cast_slice(&[
            [0f32, 0., 0., 1.],
            [0., 0., 0.5f32.sqrt(), 0.5f32.sqrt()],
        ]));
        std::fs::write(f.join("b.bin"), &b).unwrap();
        let text = serde_json::json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0, 3]}],
            "nodes": [{"name": "Rig", "scale": [0.5, 0.5, 0.5], "children": [1]}, {"name": "Hips", "children": [2]}, {"name": "Spine", "translation": [0, 2, 0]},
                {"name": "Strip", "mesh": 0, "skin": 0, "translation": [5, 5, 5]}],
            "skins": [{"joints": [1, 2], "inverseBindMatrices": 4}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 3}, "indices": 1}]}],
            "animations": [{"name": "Bend", "samplers": [{"input": 5, "output": 6}], "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}]}],
            "buffers": [{"uri": "b.bin", "byteLength": b.len()}], "bufferViews": views,
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.1, 0, 0], "max": [0.1, 2, 0]},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"},
                {"bufferView": 2, "componentType": 5121, "count": 4, "type": "VEC4"},
                {"bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC4"},
                {"bufferView": 4, "componentType": 5126, "count": 2, "type": "MAT4"},
                {"bufferView": 5, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.5], "max": [1.5]},
                {"bufferView": 6, "componentType": 5126, "count": 2, "type": "VEC4"},
            ],
        });
        std::fs::write(f.join("bend.gltf"), text.to_string()).unwrap();
        check_bend(&read(&f.join("bend.gltf"), 1.0, false).unwrap(), "gltf");

        // Taken into a project, saved, given another animation, and opened again.
        let models = f.join("models");
        let mut library = crate::assets::Library::default();
        library
            .import(&models, "strip", &f.join("bend.gltf"), Default::default())
            .unwrap();
        assert_eq!(
            library
                .import_motion(&models, "strip", &f.join("bend.fbx"), Some("Bow"))
                .unwrap(),
            ["Bow"]
        );
        let mut again = crate::assets::Library::default();
        again.need(&models, "strip").unwrap();
        let r = again.models[0].1.rig.clone().unwrap();
        assert_eq!(r.names(), ["Bend", "Bow"]);
        let same = r.figure(&r.clips[0].places[r.clips[0].places.len() - r.bones.len()..]);
        let bow = r.figure(&r.clips[1].places[r.clips[1].places.len() - r.bones.len()..]);
        assert!(
            same.iter()
                .flatten()
                .zip(bow.iter().flatten())
                .all(|(a, b)| a.abs_diff_eq(*b, 1e-3)),
            "{same:?} {bow:?}"
        );
        let _ = std::fs::remove_dir_all(f);
    }

    /// Z is up and the unit is a centimetre, as Unreal exports it.
    #[test]
    fn reads_an_fbx_with_its_units_axes_and_picture() {
        let f = folder("fbx");
        std::fs::write(f.join("slab.fbx"), include_str!("../tests/slab.fbx")).unwrap();
        RgbaImage::from_pixel(8, 8, image::Rgba([10, 200, 10, 255]))
            .save(f.join("paint_color.png"))
            .unwrap();
        let i = read(&f.join("slab.fbx"), 1.0, false).unwrap();
        assert!(
            (i.model.size - Vec3::new(2.0, 1.0, 0.005)).length() < 1e-3,
            "{:?}",
            i.model.size
        );
        assert!(i.recipes[0].color_picture.is_some());
        let v = i
            .model
            .mesh
            .vertices
            .iter()
            .find(|v| v.pos[0] < 0.0 && v.pos[1] < 0.0)
            .unwrap();
        assert_eq!(v.uv, [0.0, 1.0]);
        assert!(v.normal[2] > 0.99, "{:?}", v.normal);
        let _ = std::fs::remove_dir_all(f);
    }
}

//! Trying a Roblox game out. The place that would be exported is run by a stand-in for Roblox, written in Luau in the
//! folder `world`, and this is what it can ask of the engine: objects, the player, keys, rays and painting.
//! It is not Roblox. What it can't do says so in the log, and the last test of a game happens on Roblox itself.

use super::values;
use super::write::{self, Report};
use crate::assets::Library;
use crate::nav::Room;
use crate::play::Game;
use crate::scene::{Light, LightKind, Object, Rgb, Scene, Shape};
use crate::vfx::show::Start;
use crate::world::{LAND, PLAYER, reach};
use glam::{Mat3, Quat, Vec3};
use mlua::serde::SerializeOptions;
use mlua::{Error, Function, IntoLuaMulti, Lua, LuaSerdeExt, MultiValue, Table, Value, Vector};
use rapier3d::parry::query;
use rapier3d::prelude::{Pose, Ray, SharedShape};
use rbx_dom_weak::WeakDom;
use rbx_reflection::{DataType, PropertyKind, Scriptability};
use rbx_types::{Ref, Variant};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The block that wedges are drawn with.
pub const WEDGE: &str = "kit/wedge/1";
/// A script that takes longer in one go is stopped, and the others go on.
const LIMIT: Duration = Duration::from_millis(400);

thread_local! {
    /// What games have put into data stores. It lasts as long as the engine is open.
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Something to paint on the screen, in points.
#[derive(Clone, Debug)]
pub struct Paint {
    pub rect: [f32; 4],
    pub clip: Option<[f32; 4]>,
    pub color: [f32; 4],
    /// Around a box, or around the letters.
    pub edge: Option<([f32; 4], f32)>,
    pub kind: Kind,
}
#[derive(Clone, Debug)]
pub enum Kind {
    Box {
        round: f32,
    },
    Words {
        text: String,
        size: f32,
        fits: bool,
        most: Option<f32>,
        wraps: bool,
        across: f32,
        down: f32,
        bold: bool,
    },
}

/// What the game and the window share while a Roblox game is tried out.
#[derive(Default)]
pub struct Panel {
    /// The screen in points, and where the mouse is on it.
    pub size: [f32; 2],
    pub mouse: [f32; 2],
    pub paint: Vec<Paint>,
    /// A script wants the mouse for itself.
    pub holds_mouse: bool,
    fresh: Vec<String>,
}

/// The place that stands in for a scene, and the scene that is left when everything in it has become a part of that.
pub struct Stage {
    pub dom: WeakDom,
    pub report: Report,
    pub scene: Scene,
}

pub fn stage(scene: &Scene, library: &Library, root: &Path) -> Result<Stage, String> {
    let place = scene
        .roblox
        .as_deref()
        .ok_or("this scene is not a Roblox game")?;
    let (dom, report) = write::place(scene, library, root)?;
    let mut left = scene.clone();
    left.objects.clear();
    left.scripts.clear();
    left.cutscenes.clear();
    left.load_distance = 0.0;
    left.menus.show.clear();
    left.player = place.player();
    Ok(Stage {
        dom,
        report,
        scene: left,
    })
}

/// What the stand-in gives back to be called.
pub struct Hooks {
    step: Function,
    run: Function,
    finish: Function,
    pressable: Function,
    press: Function,
    half: Cell<bool>,
}

type Shares = Rc<RefCell<Game>>;

fn wrong(e: impl std::fmt::Display) -> Error {
    Error::runtime(e.to_string())
}
fn give(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}
fn take(v: Vector) -> mlua::Result<Vec3> {
    let v = Vec3::new(v.x(), v.y(), v.z());
    if v.is_finite() && v.abs().max_element() < 1e5 {
        Ok(v)
    } else {
        Err(wrong(
            "a place or direction is infinite, not a number or much too far away",
        ))
    }
}
fn turned(r: Vector, u: Vector, b: Vector) -> mlua::Result<Quat> {
    let m = Mat3::from_cols(take(r)?, take(u)?, take(b)?);
    let q = Quat::from_mat3(&m).normalize();
    if q.is_finite() {
        Ok(q)
    } else {
        Ok(Quat::IDENTITY)
    }
}
fn rgb(c: [f32; 3]) -> Rgb {
    Rgb(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}
/// Lists and tables come as they are, without nulls of their own kind.
fn plain() -> SerializeOptions {
    SerializeOptions::new()
        .set_array_metatable(false)
        .serialize_none_to_null(false)
        .serialize_unit_to_null(false)
}

/// A value of the file as the stand-in reads it. Those with several numbers are lists with the name of their kind under `t`.
fn raw(lua: &Lua, v: &Variant, kind: Option<&str>) -> mlua::Result<Value> {
    let list = |t: &str, n: Vec<f64>| -> mlua::Result<Value> {
        let table = lua.create_sequence_from(n)?;
        table.set("t", t)?;
        Ok(Value::Table(table))
    };
    let v3 = |v: &rbx_types::Vector3| Value::Vector(Vector::new(v.x, v.y, v.z));
    let color = |r: f32, g: f32, b: f32| list("Color3", vec![r as f64, g as f64, b as f64]);
    Ok(match v {
        Variant::Bool(b) => Value::Boolean(*b),
        Variant::Float32(n) => Value::Number(*n as f64),
        Variant::Float64(n) => Value::Number(*n),
        Variant::Int32(n) => Value::Number(*n as f64),
        Variant::Int64(n) => Value::Number(*n as f64),
        Variant::String(s) => Value::String(lua.create_string(s)?),
        Variant::ContentId(c) => Value::String(lua.create_string(c.as_str())?),
        Variant::Content(c) => Value::String(lua.create_string(c.as_uri().unwrap_or_default())?),
        Variant::Vector3(v) => v3(v),
        Variant::Vector2(v) => list("Vector2", vec![v.x as f64, v.y as f64])?,
        Variant::CFrame(c) | Variant::OptionalCFrame(Some(c)) => {
            let o = &c.orientation;
            let t = lua.create_table()?;
            t.set("t", "CFrame")?;
            t.set(1, v3(&c.position))?;
            t.set(2, Vector::new(o.x.x, o.y.x, o.z.x))?;
            t.set(3, Vector::new(o.x.y, o.y.y, o.z.y))?;
            t.set(4, Vector::new(o.x.z, o.y.z, o.z.z))?;
            Value::Table(t)
        }
        Variant::Color3(c) => color(c.r, c.g, c.b)?,
        Variant::Color3uint8(c) => {
            color(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0)?
        }
        Variant::BrickColor(b) => list("BrickColor", vec![*b as u16 as f64])?,
        Variant::UDim(u) => list("UDim", vec![u.scale as f64, u.offset as f64])?,
        Variant::UDim2(u) => list(
            "UDim2",
            vec![
                u.x.scale as f64,
                u.x.offset as f64,
                u.y.scale as f64,
                u.y.offset as f64,
            ],
        )?,
        Variant::NumberRange(n) => list("NumberRange", vec![n.min as f64, n.max as f64])?,
        Variant::NumberSequence(s) => list(
            "NumberSequence",
            s.keypoints
                .iter()
                .flat_map(|k| [k.time as f64, k.value as f64])
                .collect(),
        )?,
        Variant::ColorSequence(s) => list(
            "ColorSequence",
            s.keypoints
                .iter()
                .flat_map(|k| {
                    [
                        k.time as f64,
                        k.color.r as f64,
                        k.color.g as f64,
                        k.color.b as f64,
                    ]
                })
                .collect(),
        )?,
        Variant::Rect(r) => list(
            "Rect",
            vec![
                r.min.x as f64,
                r.min.y as f64,
                r.max.x as f64,
                r.max.y as f64,
            ],
        )?,
        Variant::Font(f) => {
            let t = lua.create_table()?;
            t.set("t", "Font")?;
            t.set(1, f.family.as_str())?;
            t.set(2, f.weight.as_u16())?;
            Value::Table(t)
        }
        Variant::Enum(e) => {
            let Some(kind) = kind else {
                return Ok(Value::Nil);
            };
            let t = lua.create_table()?;
            t.set("t", "Enum")?;
            t.set(1, kind)?;
            t.set(2, e.to_u32())?;
            Value::Table(t)
        }
        _ => Value::Nil,
    })
}
/// Which enum a property takes.
fn enum_of(class: &str, name: &str) -> Option<&'static str> {
    match &values::property(name, class)?.data_type {
        DataType::Enum(e) => Some(e),
        _ => None,
    }
}

/// A class with the classes it is built on, and the properties that scripts see.
fn class(lua: &Lua, name: &str) -> mlua::Result<Option<Table>> {
    let Some(c) = values::class(name) else {
        return Ok(None);
    };
    let (out, bases, props, fixed) = (
        lua.create_table()?,
        lua.create_table()?,
        lua.create_table()?,
        lua.create_table()?,
    );
    for s in values::known().superclasses_iter(c) {
        bases.push(s.name)?;
        for p in s.properties.values() {
            let hidden = matches!(p.scriptability, Scriptability::None) && p.name != "Source";
            if hidden
                || matches!(p.kind, PropertyKind::Alias { .. })
                || props.contains_key(p.name)?
            {
                continue;
            }
            let kind = match &p.data_type {
                DataType::Value(t) => format!("{t:?}"),
                DataType::Enum(e) => format!("Enum.{e}"),
                _ => continue,
            };
            if matches!(p.scriptability, Scriptability::Read) {
                fixed.set(p.name, true)?;
            }
            props.set(p.name, kind)?;
        }
    }
    out.set("bases", bases)?;
    out.set("props", props)?;
    out.set("fixed", fixed)?;
    out.set("make", values::can_make(name))?;
    Ok(Some(out))
}
fn defaults(lua: &Lua, name: &str) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    let Some(c) = values::class(name) else {
        return Ok(out);
    };
    for s in values::known().superclasses_iter(c) {
        for (k, v) in &s.default_properties {
            // Under the name that scripts use, if the file has another one for it.
            let Some(p) = values::property(k, name) else {
                continue;
            };
            if !out.contains_key(p.name)? {
                out.set(p.name, raw(lua, v, enum_of(name, p.name))?)?;
            }
        }
    }
    Ok(out)
}

/// All instances in a row, each after the one it lies in.
fn tree(lua: &Lua, dom: &WeakDom) -> mlua::Result<Table> {
    let all = lua.create_table()?;
    let mut numbers: HashMap<Ref, usize> = HashMap::new();
    let order: Vec<Ref> = {
        let mut order = vec![dom.root_ref()];
        let mut at = 0;
        while at < order.len() {
            order.extend(
                dom.get_by_ref(order[at])
                    .map(|i| i.children())
                    .unwrap_or_default(),
            );
            at += 1;
        }
        order
    };
    numbers.extend(order.iter().enumerate().map(|(n, r)| (*r, n + 1)));
    for r in &order {
        let Some(i) = dom.get_by_ref(*r) else {
            continue;
        };
        let (t, props, attrs, tags, refs) = (
            lua.create_table()?,
            lua.create_table()?,
            lua.create_table()?,
            lua.create_table()?,
            lua.create_table()?,
        );
        t.set("class", i.class.as_str())?;
        t.set("name", i.name.as_str())?;
        t.set("parent", numbers.get(&i.parent()).copied().unwrap_or(0))?;
        for (k, v) in &i.properties {
            match v {
                Variant::Tags(l) => l.iter().try_for_each(|l| tags.push(l))?,
                Variant::Attributes(a) => {
                    for (k, v) in a.iter() {
                        attrs.set(k.as_str(), raw(lua, v, None)?)?;
                    }
                }
                Variant::Ref(to) => {
                    if let Some(n) = numbers.get(to) {
                        refs.set(k.as_str(), *n)?;
                    }
                }
                _ => {
                    let name = values::property(k, &i.class).map_or(k.as_str(), |p| p.name);
                    props.set(name, raw(lua, v, enum_of(&i.class, name))?)?;
                }
            }
        }
        for (k, v) in [
            ("props", props),
            ("attrs", attrs),
            ("tags", tags),
            ("refs", refs),
        ] {
            t.set(k, v)?;
        }
        all.push(t)?;
    }
    Ok(all)
}

/// The engine's object for a part as the stand-in describes it.
fn object(t: &Table) -> mlua::Result<Object> {
    let shape: String = t.get("shape")?;
    let mut o = Object {
        name: t.get("name")?,
        solid: t.get("solid")?,
        dynamic: t.get("dynamic")?,
        visible: t.get("visible")?,
        ..Default::default()
    };
    match shape.as_str() {
        "sphere" => o.shape = Shape::Sphere,
        "cylinder" => o.shape = Shape::Cylinder,
        "wedge" => (o.shape, o.model) = (Shape::Model, Some(WEDGE.into())),
        _ => o.shape = Shape::Box,
    }
    let (at, turn) = (
        take(t.get("at")?)?,
        turned(t.get("r")?, t.get("u")?, t.get("b")?)?,
    );
    o.position = at.to_array();
    let (y, x, z) = turn.to_euler(glam::EulerRot::YXZ);
    o.rotation = [x, y, z].map(f32::to_degrees);
    o.size = take(t.get("size")?)?.to_array();
    o.material = write::material_back(&t.get::<String>("material")?);
    o.tint = Some(rgb(t.get("color")?));
    o.glow = if o.material == crate::scene::Material::Glowing {
        1.6
    } else {
        0.0
    };
    o.effect = t.get("effect")?;
    if let Some(l) = t.get::<Option<Table>>("light")? {
        o.light = Some(Light {
            kind: if l.get("spot")? {
                LightKind::Spot
            } else {
                LightKind::Point
            },
            color: rgb(l.get("color")?),
            intensity: l.get::<f32>("strength")?.clamp(0.0, 1000.0),
            range: l.get::<f32>("range")?.clamp(0.1, 100.0),
            angle: l.get::<f32>("angle")?.clamp(1.0, 170.0),
            shadows: false,
            // Scripts change lights a lot, and bounced light takes its time.
            bounce: false,
            ..Default::default()
        });
    }
    Ok(o)
}

/// About how wide words are, in points. Painting knows it exactly, but the layout comes before that.
fn width(text: &str, size: f32) -> f32 {
    let of = |c: char| match c {
        'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '(' | ')' | 'I' => 0.27,
        'f' | 't' | 'r' | ' ' => 0.33,
        'm' | 'w' | 'M' | 'W' => 0.84,
        'A'..='Z' => 0.65,
        _ => 0.54,
    };
    text.chars().map(of).sum::<f32>() * size
}

fn paint(t: &Table) -> mlua::Result<Paint> {
    let n = |k: &str| t.get::<Option<f32>>(k).map(|v| v.unwrap_or(0.0));
    let kind = match t.get::<String>("kind")?.as_str() {
        "text" => Kind::Words {
            text: t.get::<String>("text")?.chars().take(4000).collect(),
            size: n("size")?.clamp(1.0, 400.0),
            fits: t.get("scaled")?,
            most: t.get("most")?,
            wraps: t.get("wrap")?,
            across: n("ax")?,
            down: n("ay")?,
            bold: t.get("bold")?,
        },
        _ => Kind::Box { round: n("r")? },
    };
    let edge = t
        .get::<Option<[f32; 4]>>("edge")?
        .map(|c| (c, n("thick").unwrap_or(1.0).max(0.5)));
    Ok(Paint {
        rect: [n("x")?, n("y")?, n("w")?, n("h")?],
        clip: t.get("clip")?,
        color: t.get("color")?,
        edge,
        kind,
    })
}

/// The eye, the directions of the view and how wide it is in degrees.
fn view(game: &Game) -> (Vec3, Quat, f32) {
    if let Some([_, (eye, target)]) = game.camera {
        let back = (eye - target).normalize_or(Vec3::Z);
        let right = Vec3::Y.cross(back).normalize_or(Vec3::X);
        return (
            eye,
            Quat::from_mat3(&Mat3::from_cols(right, back.cross(right), back)),
            game.player.settings.fov,
        );
    }
    let v = game.player.view(&game.world, 1.0);
    (v.eye, v.rot, v.fov.to_degrees())
}

fn who(data: u128) -> i64 {
    match data {
        LAND => -1,
        PLAYER => 0,
        id => id as i64,
    }
}

/// Everything that the stand-in can ask for.
fn host(
    lua: &Lua,
    game: &Shares,
    deadline: &Rc<Cell<Option<Instant>>>,
    dom: WeakDom,
) -> mlua::Result<Table> {
    let h = lua.create_table()?;
    macro_rules! tell {
        ($name:literal, |$lua:tt, $g:ident, $args:tt : $kind:ty| $body:expr) => {{
            let gm = game.clone();
            h.set(
                $name,
                lua.create_function(move |$lua: &Lua, $args: $kind| {
                    let $g = &gm;
                    $body
                })?,
            )?;
        }};
    }
    tell!("vector_meta", |lua, _g, t: Table| {
        lua.set_type_metatable::<Vector>(Some(t));
        Ok(())
    });
    let end = deadline.clone();
    tell!("watch", |_, _g, _: ()| {
        end.set(Some(Instant::now() + LIMIT));
        Ok(())
    });
    tell!("log", |_, g, (text, bad): (mlua::LuaString, bool)| {
        let g = &mut *g.borrow_mut();
        let text = text.to_string_lossy();
        g.log.errors += bad as u32;
        let time = g.world.time;
        g.log
            .add(time, if bad { format!("error: {text}") } else { text });
        Ok(())
    });
    tell!("load", |lua,
                   _g,
                   (source, name, env): (
        mlua::LuaString,
        String,
        Table
    )| {
        match lua
            .load(source.as_bytes().to_vec())
            .set_name(format!("={name}"))
            .set_environment(env)
            .into_function()
        {
            Ok(f) => (f, Value::Nil).into_lua_multi(lua),
            Err(e) => (
                Value::Nil,
                e.to_string()
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim_start_matches("syntax error: ")
                    .to_string(),
            )
                .into_lua_multi(lua),
        }
    });

    // What Roblox knows
    tell!("class", |lua, _g, name: String| class(lua, &name));
    tell!("defaults", |lua, _g, name: String| defaults(lua, &name));
    tell!("enum", |lua, _g, name: String| {
        let Some(e) = values::known().enums.get(name.as_str()) else {
            return Ok(None);
        };
        lua.create_table_from(e.items.iter().map(|(k, v)| (*k, *v)))
            .map(Some)
    });
    tell!("bricks", |lua, _g, _: ()| {
        let all = lua.create_table()?;
        for b in (1..=1032).filter_map(rbx_types::BrickColor::from_number) {
            let (t, c) = (lua.create_table()?, b.to_color3uint8());
            t.push(b as u16)?;
            t.push(b.to_string())?;
            [c.r, c.g, c.b].into_iter().try_for_each(|v| t.push(v))?;
            all.push(t)?;
        }
        Ok(all)
    });
    let dom = Rc::new(dom);
    tell!("tree", |lua, _g, _: ()| tree(lua, &dom));
    tell!("json_encode", |lua, _g, v: Value| {
        let v: serde_json::Value = lua
            .from_value(v)
            .map_err(|e| wrong(format!("this can't be written as JSON: {e}")))?;
        Ok(v.to_string())
    });
    tell!(
        "json_decode",
        |lua, _g, t: mlua::LuaString| match serde_json::from_slice::<serde_json::Value>(
            &t.as_bytes()
        ) {
            Ok(v) => (lua.to_value_with(&v, plain())?, Value::Nil).into_lua_multi(lua),
            Err(e) => (Value::Nil, e.to_string()).into_lua_multi(lua),
        }
    );
    tell!("kept", |_, _g, _: ()| Ok(KEPT.with_borrow(Clone::clone)));
    tell!("keep", |_, _g, t: String| {
        KEPT.set(t);
        Ok(())
    });

    // Parts
    tell!("make", |_, g, t: Table| {
        let o = object(&t)?;
        let mut g = g.borrow_mut();
        match g.world.spawn(o) {
            Ok(id) => Ok(Some(id)),
            Err(e) => {
                g.log.errors += 1;
                let time = g.world.time;
                g.log
                    .add(time, format!("error: a part could not be shown: {e}"));
                Ok(None)
            }
        }
    });
    tell!("change", |_, g, (id, t): (u32, Table)| {
        let mut new = object(&t)?;
        let w = &mut g.borrow_mut().world;
        let Some(i) = w.at(id) else { return Ok(()) };
        new.id = id;
        let old = std::mem::replace(&mut w.scene.objects[i], new);
        let now = &w.scene.objects[i];
        let body = (now.size, now.solid, now.dynamic, now.shape)
            != (old.size, old.solid, old.dynamic, old.shape);
        let (fx, pos, rot) = (now.effect != old.effect, now.pos(), now.quat());
        w.changed = true;
        if body {
            w.things[i].new = (pos, rot);
            w.remake(id);
        } else if (pos, rot) != w.things[i].new {
            w.set_pose(id, pos, rot, true);
        }
        if fx {
            w.show_effect(id, false).map_err(wrong)?;
        }
        Ok(())
    });
    tell!("drop", |_, g, id: u32| {
        g.borrow_mut().world.destroy(id);
        Ok(())
    });
    tell!("pose", |_,
                   g,
                   (id, p, r, u, b, _loose): (
        u32,
        Vector,
        Vector,
        Vector,
        Vector,
        bool
    )| {
        let (p, q) = (take(p)?, turned(r, u, b)?);
        let w = &mut g.borrow_mut().world;
        let Some(i) = w.at(id) else { return Ok(()) };
        // What jumps far appears there, and doesn't fly through everything in between.
        let jump = w.things[i].new.0.distance_squared(p) > 4.0;
        w.set_pose(id, p, q, jump);
        Ok(())
    });
    tell!("moving", |lua, g, _: ()| {
        let w = &g.borrow().world;
        let all: Vec<(u32, Vec3, Quat)> = w
            .scene
            .objects
            .iter()
            .zip(&w.things)
            .filter(|(_, t)| {
                t.body
                    .and_then(|b| w.physics.bodies.get(b))
                    .is_some_and(|b| !b.is_sleeping())
            })
            .map(|(o, t)| (o.id, t.new.0, t.new.1))
            .collect();
        let all = RefCell::new(all.into_iter());
        lua.create_function(move |lua, _: MultiValue| match all.borrow_mut().next() {
            Some((id, p, q)) => (
                id,
                give(p),
                give(q * Vec3::X),
                give(q * Vec3::Y),
                give(q * Vec3::Z),
            )
                .into_lua_multi(lua),
            None => Value::Nil.into_lua_multi(lua),
        })
    });
    tell!("velocity", |_, g, id: u32| {
        let w = &g.borrow().world;
        let b = w
            .at(id)
            .and_then(|i| w.things[i].body)
            .and_then(|b| w.physics.bodies.get(b));
        Ok(b.map_or((give(Vec3::ZERO), give(Vec3::ZERO)), |b| {
            (give(b.linvel()), give(b.angvel()))
        }))
    });
    tell!("set_velocity", |_,
                           g,
                           (id, way, turn): (
        u32,
        Option<Vector>,
        Option<Vector>
    )| {
        let w = &mut g.borrow_mut().world;
        if let Some(b) = w
            .at(id)
            .and_then(|i| w.things[i].body)
            .and_then(|b| w.physics.bodies.get_mut(b))
        {
            if let Some(v) = way {
                b.set_linvel(take(v)?, true);
            }
            if let Some(v) = turn {
                b.set_angvel(take(v)?, true);
            }
        }
        Ok(())
    });
    tell!("touches", |_, g, (movers, soft): (Vec<u32>, Vec<u32>)| {
        let g = g.borrow();
        let w = &g.world;
        let mut out: Vec<Vector> = vec![];
        let tall = g.player.settings.height;
        let radius = g.player.radius() + 0.06;
        let body = SharedShape::capsule_y(tall * 0.5 - radius + 0.06, radius);
        let feet = g.player.feet();
        let mut who_moves = vec![];
        if g.player.enabled {
            who_moves.push((
                0u32,
                body,
                (feet + Vec3::Y * tall * 0.5, Quat::IDENTITY),
                tall,
            ));
        }
        who_moves.extend(movers.iter().filter_map(|id| {
            w.object(*id)
                .zip(w.at(*id))
                .map(|(o, i)| (*id, reach(o), w.things[i].new, o.scale().length()))
        }));
        let quiet: Vec<_> = soft
            .iter()
            .filter_map(|id| {
                w.object(*id)
                    .zip(w.at(*id))
                    .map(|(o, i)| (*id, reach(o), w.things[i].new, o.scale().length()))
            })
            .collect();
        for (id, shape, at, size) in &who_moves {
            let mut add = |other: u32, y: f32| {
                out.push(Vector::new(
                    *id as f32,
                    other as f32,
                    if *id == 0 {
                        (y - feet.y).clamp(0.0, tall)
                    } else {
                        0.0
                    },
                ))
            };
            for d in w.overlaps(shape, *at, *id) {
                if let Ok(other) = u32::try_from(d)
                    && let Some(o) = w.object(other)
                {
                    add(other, o.position[1]);
                }
            }
            for (other, s, place, big) in &quiet {
                let near = place.0.distance(at.0) < (size + big) * 0.55;
                let pose = |p: &(Vec3, Quat)| Pose::from_parts(p.0, p.1);
                if near
                    && other != id
                    && query::intersection_test(&pose(at), &**shape, &pose(place), &**s)
                        .is_ok_and(|x| x.intersecting)
                {
                    add(*other, place.0.y);
                }
            }
        }
        Ok(out)
    });
    tell!("ray", |lua,
                  g,
                  (from, way, far, skip): (
        Vector,
        Vector,
        f32,
        Vec<i64>
    )| {
        let (from, way) = (take(from)?, take(way)?.normalize_or_zero());
        let w = &g.borrow().world;
        let mut best = w.ray(from, way, far, |d| skip.contains(&who(d))).map(|h| {
            (
                if h.land {
                    -1
                } else {
                    h.object.map_or(0, i64::from)
                },
                h.position,
                h.normal,
                h.distance,
            )
        });
        // Rays of Roblox also meet what nobody bumps into.
        let ray = Ray::new(from, way);
        for (o, t) in w
            .scene
            .objects
            .iter()
            .zip(&w.things)
            .filter(|(o, t)| !o.solid && t.collider.is_none())
        {
            let (near, r) = (best.map_or(far, |b| b.3), o.scale().length() * 0.5);
            let to = t.new.0 - from;
            let along = to.dot(way).clamp(0.0, near);
            if (to - way * along).length_squared() > r * r || skip.contains(&(o.id as i64)) {
                continue;
            }
            if let Some(hit) = reach(o).cast_ray_and_get_normal(
                &Pose::from_parts(t.new.0, t.new.1),
                &ray,
                near,
                true,
            ) {
                best = Some((
                    o.id as i64,
                    from + way * hit.time_of_impact,
                    hit.normal,
                    hit.time_of_impact,
                ));
            }
        }
        match best {
            Some((id, at, normal, _)) => (id, give(at), give(normal)).into_lua_multi(lua),
            None => Value::Nil.into_lua_multi(lua),
        }
    });
    tell!("around", |_,
                     g,
                     (at, r, u, b, size): (
        Vector,
        Option<Vector>,
        Option<Vector>,
        Option<Vector>,
        Vector
    )| {
        let (at, half) = (take(at)?, take(size)? * 0.5);
        let (shape, turn) = match (r, u, b) {
            (Some(r), Some(u), Some(b)) => (
                SharedShape::cuboid(half.x, half.y, half.z),
                turned(r, u, b)?,
            ),
            _ => (SharedShape::ball(half.x), Quat::IDENTITY),
        };
        let w = &g.borrow().world;
        let mut ids: Vec<i64> = w
            .overlaps(&shape, (at, turn), 0)
            .into_iter()
            .map(who)
            .collect();
        let pose = Pose::from_parts(at, turn);
        ids.extend(
            w.scene
                .objects
                .iter()
                .zip(&w.things)
                .filter(|(o, t)| {
                    !o.solid
                        && t.collider.is_none()
                        && query::intersection_test(
                            &pose,
                            &*shape,
                            &Pose::from_parts(t.new.0, t.new.1),
                            &*reach(o),
                        )
                        .is_ok_and(|x| x.intersecting)
                })
                .map(|(o, _)| o.id as i64),
        );
        Ok(ids)
    });
    tell!("find_way", |_,
                       g,
                       (a, b, radius, height): (
        Vector,
        Vector,
        f32,
        f32
    )| {
        let (a, b) = (take(a)?, take(b)?);
        let way = g.borrow_mut().world.find_way(
            Room {
                radius: radius.clamp(0.15, 3.0),
                height: height.clamp(0.2, 20.0),
            },
            a,
            b,
        );
        Ok((
            way.whole,
            way.points.into_iter().map(give).collect::<Vec<_>>(),
        ))
    });

    // The player
    tell!("player", |lua, g, _: ()| {
        let g = &*g.borrow();
        let p = &g.player;
        let t = lua.create_table()?;
        t.set("feet", give(p.feet()))?;
        t.set("facing", p.facing)?;
        t.set("velocity", give(p.velocity))?;
        t.set("grounded", p.grounded())?;
        let m = g.world.input.moves();
        let wish = Quat::from_rotation_y(p.yaw)
            * Vec3::new(m.walk.x, 0.0, -m.walk.y).clamp_length_max(1.0);
        t.set("wish", give(wish))?;
        if p.grounded() {
            let below = g
                .world
                .ray(p.feet() + Vec3::Y * 0.1, Vec3::NEG_Y, 0.5, |d| d == PLAYER);
            t.set("under", below.and_then(|h| h.object))?;
        }
        Ok(t)
    });
    tell!("player_set", |_, g, t: Table| {
        let p = &mut g.borrow_mut().player;
        let n = |k: &str| t.get::<Option<f32>>(k).map(|v| v.filter(|v| v.is_finite()));
        if let Some(v) = n("speed")? {
            (p.settings.walk_speed, p.settings.run_speed) =
                (v.clamp(0.0, 200.0), v.clamp(0.0, 200.0));
        }
        if let Some(v) = n("jump")? {
            p.settings.jump_height = v.clamp(0.0, 100.0);
        }
        if let Some(v) = n("gravity")? {
            p.settings.gravity = v.clamp(0.1, 400.0);
        }
        if let Some(v) = n("fov")? {
            p.settings.fov = v.clamp(10.0, 120.0);
        }
        if let Some(v) = t.get::<Option<bool>>("still")? {
            p.enabled = !v;
        }
        if let Some(v) = t.get::<Option<bool>>("shown")? {
            p.hidden = !v;
        }
        Ok(())
    });
    tell!("player_place", |_, g, (at, yaw): (Vector, f32)| {
        let p = &mut g.borrow_mut().player;
        p.place(take(at)?);
        p.face(yaw);
        Ok(())
    });
    tell!("player_look", |_, g, yaw: f32| {
        g.borrow_mut().player.turn(yaw, -0.2);
        Ok(())
    });
    tell!("player_launch", |_, g, v: Vector| {
        g.borrow_mut().player.launch(take(v)?);
        Ok(())
    });
    tell!("player_jump", |_, g, _: ()| {
        g.borrow_mut().player.jump();
        Ok(())
    });

    // Keys, the screen and the view
    tell!("keys", |_, g, _: ()| {
        let w = &mut g.borrow_mut().world;
        let down: Vec<String> = w.input.held().cloned().collect();
        let p = w.roblox.get_or_insert_default();
        Ok((down, std::mem::take(&mut p.fresh), p.mouse[0], p.mouse[1]))
    });
    tell!("mouse", |_, g, held: bool| {
        g.borrow_mut()
            .world
            .roblox
            .get_or_insert_default()
            .holds_mouse = held;
        Ok(())
    });
    tell!("pointer", |_, g, _: ()| {
        let (a, b) = g.borrow().world.input.pointer;
        Ok((give(a), give(b.normalize_or(Vec3::NEG_Z))))
    });
    tell!("screen", |_, g, _: ()| {
        let [w, h] = g
            .borrow()
            .world
            .roblox
            .as_ref()
            .map_or([0.0; 2], |p| p.size);
        Ok(if w > 1.0 {
            Vector::new(w, h, 0.0)
        } else {
            Vector::new(1280.0, 720.0, 0.0)
        })
    });
    tell!("draw", |_, g, all: Vec<Table>| {
        let all = all.iter().map(paint).collect::<mlua::Result<Vec<_>>>()?;
        let w = &mut g.borrow_mut().world;
        w.roblox.get_or_insert_default().paint = all;
        w.texts_changed = true;
        Ok(())
    });
    tell!("text_width", |_, _g, (text, size): (String, f32)| Ok(
        width(&text, size)
    ));
    tell!("view", |_, g, _: ()| {
        let (eye, q, fov) = view(&g.borrow());
        Ok((
            give(eye),
            give(q * Vec3::X),
            give(q * Vec3::Y),
            give(q * Vec3::Z),
            fov,
        ))
    });
    tell!(
        "camera",
        |_, g, (eye, to): (Option<Vector>, Option<Vector>)| {
            let c = &mut g.borrow_mut().camera;
            *c = match (eye, to) {
                (Some(e), Some(t)) => {
                    let new = (take(e)?, take(t)?);
                    Some([c.map_or(new, |c| c[0]), new])
                }
                _ => None,
            };
            Ok(())
        }
    );
    tell!("effect", |_, g, (name, at, size): (String, Vector, f32)| {
        let at = take(at)?;
        g.borrow_mut()
            .world
            .effect(
                &name,
                Start {
                    at,
                    size,
                    ..Default::default()
                },
            )
            .map(drop)
            .map_err(wrong)
    });
    tell!(
        "burst",
        |_, g, (at, count, color): (Vector, f32, [f32; 3])| {
            let at = take(at)?;
            g.borrow_mut()
                .world
                .burst(at, count.clamp(0.0, 200.0) as usize, 3.0, 0.08, rgb(color));
            Ok(())
        }
    );
    Ok(h)
}

const WORLD: [(&str, &str); 5] = [
    ("types", include_str!("world/types.luau")),
    ("world", include_str!("world/world.luau")),
    ("space", include_str!("world/space.luau")),
    ("player", include_str!("world/player.luau")),
    ("screen", include_str!("world/screen.luau")),
];

/// Start the game. Its scripts begin with the first step.
pub fn begin(
    lua: &Lua,
    game: &Shares,
    deadline: &Rc<Cell<Option<Instant>>>,
    dom: WeakDom,
) -> mlua::Result<Hooks> {
    // A large place takes a moment to build, and that is no endless loop.
    deadline.set(Some(Instant::now() + Duration::from_secs(30)));
    game.borrow_mut().world.roblox.get_or_insert_default();
    let env = lua.create_table()?;
    let meta = lua.create_table()?;
    meta.set("__index", lua.globals())?;
    env.set_metatable(Some(meta))?;
    env.set("host", host(lua, game, deadline, dom)?)?;
    for (name, text) in WORLD {
        // The last three add to what `world` has given back.
        let out: Table = lua
            .load(text)
            .set_name(format!("=railshot-{name}"))
            .set_environment(env.clone())
            .eval()?;
        env.set(name, out)?;
    }
    let w: Table = env.get("world")?;
    w.get::<Function>("build")?.call::<()>(())?;
    Ok(Hooks {
        step: w.get("step")?,
        run: w.get("run")?,
        finish: w.get("finish")?,
        pressable: w.get("pressable")?,
        press: w.get("press_by_name")?,
        half: Cell::new(false),
    })
}

impl Hooks {
    /// One step of the engine. Roblox runs scripts 60 times a second, which is every other step.
    pub fn step(&self, game: &Shares, dt: f32) -> mlua::Result<()> {
        {
            let w = &mut game.borrow_mut().world;
            let new: Vec<String> = w.input.fresh().cloned().collect();
            w.roblox.get_or_insert_default().fresh.extend(new);
        }
        if self.half.replace(!self.half.get()) {
            return Ok(());
        }
        self.step.call(dt * 2.0)
    }
    pub fn run(&self, lua: &Lua, code: &str) -> mlua::Result<serde_json::Value> {
        lua.from_value(self.run.call::<Value>(code)?)
    }
    /// The player leaves, and the server ends.
    pub fn finish(&self) -> mlua::Result<()> {
        self.finish.call(())
    }
    /// What can be pressed on the screen and in the world.
    pub fn pressable(&self, lua: &Lua) -> mlua::Result<serde_json::Value> {
        lua.from_value(self.pressable.call::<Value>(())?)
    }
    pub fn press(&self, name: &str) -> mlua::Result<String> {
        let (done, why): (Option<String>, Option<String>) = self.press.call(name)?;
        done.ok_or_else(|| wrong(why.unwrap_or_default()))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::play::Play;
    use crate::player::Input;
    use crate::roblox::Place;

    /// A game in a folder of its own, with scripts by their names.
    pub fn play(name: &str, mut scene: Scene, scripts: &[(&str, &str)]) -> Play {
        let root =
            std::env::temp_dir().join(format!("railshot-roblox-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (n, text) in scripts {
            crate::roblox::save(&root, n, text).unwrap();
        }
        let place = scene.roblox.get_or_insert_default();
        place.scripts.extend(
            scripts
                .iter()
                .filter(|s| !s.0.ends_with(".module") || true)
                .map(|s| s.0.to_string()),
        );
        let mut library = Library::default();
        library.make_blocks(
            scene
                .objects
                .iter()
                .filter_map(|o| o.model.as_deref())
                .chain([WEDGE]),
        );
        Play::new(&scene, Rc::new(library), &root.join("scripts"))
    }
    pub fn go(p: &mut Play, seconds: f32, walk: glam::Vec2) {
        for _ in 0..(seconds * 120.0) as usize {
            p.update(
                crate::world::STEP,
                Input {
                    walk,
                    ..Default::default()
                },
            );
        }
    }
    pub fn log(p: &Play) -> String {
        p.game()
            .log
            .lines
            .iter()
            .map(|l| l.1.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn floor() -> Scene {
        let ground = Object {
            id: 1,
            name: "Floor".into(),
            position: [0.0, -0.5, 0.0],
            size: [60.0, 1.0, 60.0],
            ..Default::default()
        };
        Scene {
            objects: vec![ground],
            roblox: Some(Box::new(Place::default())),
            ..Default::default()
        }
    }

    #[test]
    fn a_place_runs_its_scripts() {
        let mut s = floor();
        s.objects.push(Object {
            id: 2,
            name: "Coins/Coin".into(),
            shape: Shape::Sphere,
            position: [0.0, 1.0, -4.0],
            size: [0.6; 3],
            solid: false,
            data: [
                ("tags".to_string(), serde_json::json!("Coin")),
                ("Worth".to_string(), serde_json::json!(5)),
            ]
            .into(),
            ..Default::default()
        });
        s.objects.push(Object {
            id: 3,
            name: "Crate".into(),
            position: [3.0, 2.0, 0.0],
            size: [1.0; 3],
            dynamic: true,
            ..Default::default()
        });
        let mut p = play(
            "runs",
            s,
            &[
                (
                    "main.server",
                    r#"
local Players = game:GetService("Players")
local Tags = game:GetService("CollectionService")
local Shared = require(game:GetService("ReplicatedStorage"):WaitForChild("shared"))
Players.PlayerAdded:Connect(function(player)
    local stats = Instance.new("Folder")
    stats.Name = "leaderstats"
    local coins = Instance.new("IntValue")
    coins.Name = "Coins"
    coins.Parent = stats
    stats.Parent = player
    print("joined", player.Name, Shared.twice(21))
end)
for _, coin in Tags:GetTagged("Coin") do
    coin.Touched:Connect(function(hit)
        local player = Players:GetPlayerFromCharacter(hit.Parent)
        if player and coin.Parent then
            player.leaderstats.Coins.Value += coin:GetAttribute("Worth")
            coin:Destroy()
            workspace.Changed:Connect(print)
        end
    end)
end
local event = Instance.new("RemoteEvent")
event.Name = "Hello"
event.Parent = game.ReplicatedStorage
event.OnServerEvent:Connect(function(player, text) print("server heard", player, text) end)
print(workspace.Coins.Coin.Position, typeof(workspace.Coins.Coin.Size), CFrame.new(1, 2, 3) * Vector3.new(0, 0, 1))
task.delay(0.5, function() print(workspace.Crate.Position.Y < 5) end)
print(pcall(function() return workspace.Nothing end))
workspace.Floor.Colour = 1
"#,
                ),
                (
                    "shared.module",
                    "return { twice = function(n) return n * 2 end }",
                ),
                (
                    "screen.client",
                    r#"
local player = game:GetService("Players").LocalPlayer
local gui = Instance.new("ScreenGui")
local button = Instance.new("TextButton")
button.Size = UDim2.fromOffset(200, 50)
button.Position = UDim2.new(0.5, -100, 1, -80)
button.Text = "Press me"
button.Parent = gui
gui.Parent = player:WaitForChild("PlayerGui")
button.Activated:Connect(function()
    button.Text = "Pressed"
    game.ReplicatedStorage:WaitForChild("Hello"):FireServer("hi")
end)
"#,
                ),
            ],
        );
        go(&mut p, 1.0, glam::Vec2::ZERO);
        let text = log(&p);
        println!("{text}");
        for part in [
            "joined Player1 42",
            "3, -12 Vector3 1, 2, 4",
            "\ntrue",
            "Nothing is not a valid member of Workspace",
            "error: main.server:",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert_eq!(p.game().log.errors, 1);
        go(&mut p, 1.5, glam::Vec2::Y);
        assert_eq!(
            p.run("game.Players.Player1.leaderstats.Coins.Value"),
            Ok(serde_json::json!(5)),
            "{}",
            log(&p)
        );
        let all = p.scripts_mut().unwrap().press_roblox(None).unwrap();
        assert_eq!(all[0]["words"], "Press me", "{all}");
        p.scripts_mut()
            .unwrap()
            .press_roblox(Some("press me"))
            .unwrap();
        go(&mut p, 0.1, glam::Vec2::ZERO);
        assert!(log(&p).contains("server heard Player1 hi"), "{}", log(&p));
        assert!(
            p.game()
                .world
                .roblox
                .as_ref()
                .unwrap()
                .paint
                .iter()
                .any(|p| matches!(&p.kind, Kind::Words { text, .. } if text == "Pressed"))
        );
    }

    /// Every starter game for Roblox, played by the stand-in.
    fn starter(name: &str) -> Play {
        let st = crate::starters::find(name).unwrap();
        let ops = st.ops(None);
        let mut library = Library::default();
        library.make_blocks(
            ops.iter()
                .flat_map(crate::doc::models_of)
                .collect::<Vec<_>>()
                .iter()
                .map(|n| n.as_str())
                .chain([WEDGE]),
        );
        // Graphics styles need a project, and light is not looked at here.
        let ops: Vec<_> = ops
            .into_iter()
            .filter(|o| o["op"] != "environment")
            .collect();
        let scene = st
            .scene(&ops, &library)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let root = std::env::temp_dir().join("railshot-no-roblox-scripts");
        let (dom, report) = write::place(&scene, &library, &root).unwrap();
        println!("{name}: {} parts, {:?}", report.parts, report.notes);
        for text in [false, true] {
            let bytes = write::bytes(&dom, text).unwrap();
            let back = if text {
                rbx_xml::from_reader_default(&bytes[..]).unwrap()
            } else {
                rbx_binary::from_reader(&bytes[..]).unwrap()
            };
            assert_eq!(
                back.descendants().count(),
                dom.descendants().count(),
                "{name}"
            );
        }
        Play::new(&scene, Rc::new(library), &root.join("scripts"))
    }
    fn ask(p: &mut Play, code: &str) -> serde_json::Value {
        p.run(code)
            .unwrap_or_else(|e| panic!("{code}: {e}\n{}", log(p)))
    }
    fn clean(p: &Play) {
        assert_eq!(p.game().log.errors, 0, "{}", log(p));
    }

    #[test]
    fn the_obby_can_be_finished() {
        let mut p = starter("roblox-obby");
        go(&mut p, 0.5, glam::Vec2::ZERO);
        clean(&p);
        // Everything in the way is run over, with a jump wherever the ground ends or lava comes.
        let mut finished = false;
        for i in 0..120 * 150 {
            let (feet, grounded) = {
                let g = p.game();
                (g.player.feet(), g.player.grounded())
            };
            let (wait, jump) = {
                let g = p.game();
                let ground = |d: f32| {
                    g.world
                        .ray(feet + Vec3::new(0.0, 1.2, -d), Vec3::NEG_Y, 2.2, |w| {
                            w == PLAYER
                        })
                        .is_some()
                };
                let lava = g
                    .world
                    .ray(feet + Vec3::Y * 0.2, Vec3::NEG_Z, 0.9, |w| w == PLAYER)
                    .is_some();
                let gap = !ground(0.5);
                let far = (2..7).any(|d| ground(d as f32 * 0.45));
                (grounded && gap && !far, grounded && (lava || gap && far))
            };
            let steer = (-feet.x * 2.0).clamp(-0.4, 0.4);
            p.update(
                crate::world::STEP,
                Input {
                    walk: if wait {
                        glam::Vec2::ZERO
                    } else {
                        glam::vec2(steer, 1.0)
                    },
                    jump,
                    ..Default::default()
                },
            );
            if i % 600 == 0 {
                println!("{:.0} s: {feet:.1}", i as f32 / 120.0);
            }
            if i % 120 == 0 && log(&p).contains("finished") || p.game().world.roblox.as_ref().unwrap().paint.iter().any(|p| matches!(&p.kind, Kind::Words { text, .. } if text.contains("You finished"))) {
                finished = true;
                break;
            }
        }
        println!("{}", log(&p));
        assert!(finished);
        go(&mut p, 1.0, glam::Vec2::ZERO);
        assert_eq!(
            ask(&mut p, "game.Players.Player1.leaderstats.Wins.Value"),
            1
        );
        assert_eq!(
            ask(&mut p, "game.Players.Player1.leaderstats.Stage.Value"),
            7
        );
        clean(&p);
    }

    #[test]
    fn the_other_starters_play() {
        let mut p = starter("roblox-blank");
        go(&mut p, 1.0, glam::Vec2::Y);
        clean(&p);

        let mut p = starter("roblox-coin-park");
        go(&mut p, 1.0, glam::Vec2::ZERO);
        ask(
            &mut p,
            "for _, c in game.CollectionService:GetTagged('Coin') do workspace.Player1:PivotTo(c:GetPivot() + Vector3.new(0, 2, 0)) task.wait(0.15) end return 1",
        );
        go(&mut p, 4.0, glam::Vec2::ZERO);
        assert!(
            ask(&mut p, "game.Players.Player1.leaderstats.Coins.Value").as_f64() > Some(14.0),
            "{}",
            log(&p)
        );
        ask(&mut p, "workspace.Player1:PivotTo(CFrame.new(0, 3, -48))");
        go(&mut p, 1.0, glam::Vec2::ZERO);
        assert!(ask(&mut p, "workspace.Gate.Door.Position.Y").as_f64() < Some(6.0));
        ask(
            &mut p,
            "workspace.Player1:PivotTo(workspace['Garden key']:GetPivot())",
        );
        go(&mut p, 0.3, glam::Vec2::ZERO);
        ask(&mut p, "workspace.Player1:PivotTo(CFrame.new(0, 3, -48))");
        go(&mut p, 1.5, glam::Vec2::ZERO);
        assert!(
            ask(&mut p, "workspace.Gate.Door.Position.Y").as_f64() > Some(12.0),
            "{}",
            log(&p)
        );
        go(&mut p, 2.0, glam::Vec2::Y);
        assert!(
            p.game().player.feet().z < -20.0,
            "through the open gate: {}",
            p.game().player.feet()
        );
        ask(&mut p, "workspace.Player1:PivotTo(CFrame.new(0, 3, -72))");
        go(&mut p, 0.6, glam::Vec2::Y);
        assert_eq!(
            ask(&mut p, "game.Players.Player1.leaderstats.Wins.Value"),
            1,
            "{}",
            log(&p)
        );
        clean(&p);

        let mut p = starter("roblox-falling-tiles");
        go(&mut p, 12.0, glam::Vec2::ZERO);
        assert!(
            p.game().player.feet().y < 6.0,
            "the round has begun: {}",
            log(&p)
        );
        go(&mut p, 12.0, glam::Vec2::ZERO);
        println!("{}", log(&p));
        assert!(
            p.game().player.feet().y > 9.0,
            "back in the lobby: {} {}",
            p.game().player.feet(),
            log(&p)
        );
        clean(&p);

        let mut p = starter("roblox-tycoon");
        go(&mut p, 1.0, glam::Vec2::ZERO);
        for (place, wait) in [
            ("workspace['Plot 1'].Claim", 1.0),
            ("workspace['Plot 1']['First dropper']", 24.0),
            ("workspace['Plot 1']['Second dropper']", 1.0),
        ] {
            ask(
                &mut p,
                &format!(
                    "workspace.Player1:PivotTo(CFrame.new({place}.Position + Vector3.new(0, 3, 0)))"
                ),
            );
            go(&mut p, wait, glam::Vec2::ZERO);
        }
        println!(
            "{} {}",
            ask(
                &mut p,
                "game.Players.Player1.leaderstats.Cash.Value .. ' ' .. tostring(game.Players.Player1:GetAttribute('SaveOwned')) .. ' ' .. #workspace:GetChildren() .. ' ' .. tostring(workspace:FindFirstChild('Part') and workspace.Part.Position)"
            ),
            log(&p)
        );
        assert_eq!(ask(&mut p, "#workspace['Plot 1']:GetChildren() > 10 and game.Players.Player1:GetAttribute('SaveOwned')").as_str().map(|s| s.contains("Second dropper")), Some(true), "{}", log(&p));
        clean(&p);
    }

    #[test]
    fn memory_stays_the_same() {
        for name in ["roblox-blank", "roblox-obby"] {
            let mut p = starter(name);
            let mut used = || {
                go(&mut p, 4.0, glam::Vec2::ZERO);
                ask(&mut p, "gcinfo()").as_f64().unwrap()
            };
            let first = used();
            let most = used().max(used()).max(used());
            assert!(
                most < first * 2.5 + 3000.0,
                "{name}: {first} KB, then {most} KB"
            );
        }
    }
}

//! What scripts keep in saved games, and the functions for saving, settings, buttons and the gamepad.

use super::{
    Error, Handle, Instance, PlayerHandle, Scripts, Shared, Shares, finite, from_lua, lua_error,
    short,
};
use crate::save::{ScriptState, Snapshot, Way, Wish};
use crate::world::PLAYER;
use glam::Vec3;
use mlua::{Lua, LuaSerdeExt, Table, Value, Vector};
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;
use std::rc::Rc;

/// Where `save.data` is kept among the tables of objects.
const KEPT: u128 = PLAYER - 1;
/// Tables inside tables, and everything together.
const DEEPEST: u32 = 40;
const MOST: usize = 2_000_000;

/// Turns what a script keeps into text for a file, and remembers what couldn't be.
#[derive(Default)]
struct Writer {
    left_out: Option<String>,
    count: usize,
}

impl Writer {
    fn skip(&mut self, what: &str) -> Json {
        self.left_out.get_or_insert_with(|| what.to_string());
        Json::Null
    }
    fn value(&mut self, v: &Value, deep: u32) -> Json {
        self.count += 1;
        if deep > DEEPEST || self.count > MOST {
            return self.skip("a table that holds itself, or too much");
        }
        match v {
            Value::Nil => Json::Null,
            Value::Boolean(b) => json!(b),
            Value::Integer(i) => json!(i),
            Value::Number(n) if n.is_finite() => json!(n),
            Value::Number(n) => json!({ "$number": n.to_string() }),
            Value::String(s) => json!(s.to_string_lossy()),
            Value::Vector(v) => json!({ "$vec": [v.x(), v.y(), v.z()] }),
            Value::UserData(u) => match u.borrow::<Handle>() {
                Ok(h) => json!({ "$object": h.id }),
                Err(_) if u.is::<PlayerHandle>() => json!({ "$player": true }),
                Err(_) => self.skip("an internal thing"),
            },
            Value::Table(t) => self.table(t, deep),
            Value::Function(_) => self.skip("a function"),
            other => self.skip(&format!("a {}", other.type_name())),
        }
    }
    fn table(&mut self, t: &Table, deep: u32) -> Json {
        let pairs: Vec<(Value, Value)> = t.pairs::<Value, Value>().flatten().collect();
        let list = t.raw_len();
        if list > 0 && list == pairs.len() {
            return (1..=list)
                .map(|i| self.value(&t.raw_get(i).unwrap_or(Value::Nil), deep + 1))
                .collect();
        }
        let word = |k: &Value| {
            k.as_string()
                .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
                .filter(|s| !s.starts_with('$'))
        };
        if let Some(words) = pairs
            .iter()
            .map(|(k, _)| word(k))
            .collect::<Option<Vec<_>>>()
        {
            let all: Map<String, Json> = words
                .into_iter()
                .zip(&pairs)
                .map(|(k, (_, v))| (k, self.value(v, deep + 1)))
                .collect();
            return Json::Object(all);
        }
        json!({ "$pairs": pairs.iter().map(|(k, v)| json!([self.value(k, deep + 1), self.value(v, deep + 1)])).collect::<Vec<_>>() })
    }
}

/// Brings it back. Objects may have got other numbers.
struct Reader<'a> {
    lua: &'a Lua,
    game: &'a Shares,
    shared: &'a Rc<Shared>,
    ids: &'a HashMap<u32, u32>,
}

impl Reader<'_> {
    fn value(&self, v: &Json) -> mlua::Result<Value> {
        Ok(match v {
            Json::Object(o) => {
                if let Some(v) = o.get("$vec") {
                    let [x, y, z]: [f32; 3] =
                        serde_json::from_value(v.clone()).map_err(lua_error)?;
                    return Ok(Value::Vector(Vector::new(x, y, z)));
                }
                if let Some(id) = o.get("$object").and_then(Json::as_u64) {
                    let id = id as u32;
                    let id = self.ids.get(&id).copied().unwrap_or(id);
                    return Ok(Value::UserData(self.lua.create_userdata(Handle {
                        id,
                        game: self.game.clone(),
                        shared: self.shared.clone(),
                    })?));
                }
                if o.contains_key("$player") {
                    return self.lua.globals().get("player");
                }
                if let Some(n) = o.get("$number").and_then(Json::as_str) {
                    return Ok(Value::Number(n.to_lowercase().parse().unwrap_or(f64::NAN)));
                }
                let t = self.lua.create_table()?;
                self.fill(&t, v)?;
                Value::Table(t)
            }
            Json::Array(_) => {
                let t = self.lua.create_table()?;
                self.fill(&t, v)?;
                Value::Table(t)
            }
            other => match self.lua.to_value(other)? {
                v if v.is_null() => Value::Nil,
                v => v,
            },
        })
    }
    /// Scripts may hold on to a table, so it stays the same and only what is in it changes.
    fn fill(&self, t: &Table, v: &Json) -> mlua::Result<()> {
        t.clear()?;
        match v {
            Json::Array(a) => a
                .iter()
                .enumerate()
                .try_for_each(|(i, v)| t.raw_set(i + 1, self.value(v)?)),
            Json::Object(o) => match o.get("$pairs").and_then(Json::as_array) {
                Some(pairs) => pairs.iter().try_for_each(|p| {
                    let k = self.value(&p[0])?;
                    if k.is_nil() || matches!(k, Value::Number(n) if n.is_nan()) {
                        Ok(())
                    } else {
                        t.raw_set(k, self.value(&p[1])?)
                    }
                }),
                None => o
                    .iter()
                    .try_for_each(|(k, v)| t.raw_set(k.as_str(), self.value(v)?)),
            },
            _ => Ok(()),
        }
    }
}

impl Scripts {
    fn write(&self, v: &Value, whose: &str) -> Json {
        let mut w = Writer::default();
        let out = w.value(v, 0);
        if let Some(what) = w.left_out {
            let g = &mut *self.game.borrow_mut();
            let line = format!("{whose} holds {what}, which can't be saved. It was left out");
            // Saving happens again and again, so once is enough.
            if !g.log.lines.iter().any(|l| l.1 == line) {
                g.log.add(g.world.time, line);
            }
        }
        out
    }

    /// The table of an object or the player, if a script has used it.
    pub fn data_of(&self, who: u128) -> Option<Json> {
        let t = self.shared.data.borrow().get(&who).cloned()?;
        // Called while the game is borrowed, so nothing is said about what is left out.
        Some(Writer::default().value(&Value::Table(t), 0))
    }
    /// `save.data`.
    pub fn kept_data(&self) -> Option<Json> {
        let t = self.shared.data.borrow().get(&KEPT).cloned()?;
        Some(self.write(&Value::Table(t), "save.data"))
    }

    /// Ask every script what it wants to keep.
    pub fn states(&mut self) -> Vec<ScriptState> {
        let mut out = vec![];
        for i in 0..self.instances.len() {
            let Instance {
                file,
                object,
                saving,
                touching,
                stopped,
                ..
            } = &self.instances[i];
            let (file, object) = (file.clone(), *object);
            let mut touching: Vec<Option<u32>> =
                touching.iter().map(|w| u32::try_from(*w).ok()).collect();
            touching.sort();
            let mut state = Json::Null;
            if let (Some(f), false) = (saving.clone(), stopped) {
                match self.guard(i, || f.call::<Value>(())) {
                    Ok(v) => state = self.write(&v, &format!("{file}.luau: saving()")),
                    Err(e) => self.fail(i, &e),
                }
            }
            if !state.is_null() || !touching.is_empty() {
                out.push(ScriptState {
                    file,
                    object,
                    state,
                    touching,
                });
            }
        }
        out
    }

    /// Start the scripts of objects that came back with a saved game.
    pub fn begin(&mut self, born: Vec<u32>) {
        self.shared.born.borrow_mut().extend(born);
        self.settle();
    }

    /// Give every script back what it has kept. Those without anything are told too, so that they can put themselves in order.
    pub fn bring_back(&mut self, s: &Snapshot, ids: &HashMap<u32, u32>) {
        let (lua, game, shared) = (self.lua.clone(), self.game.clone(), self.shared.clone());
        let r = Reader {
            lua: &lua,
            game: &game,
            shared: &shared,
            ids,
        };
        let now = |id: u32| ids.get(&id).copied().unwrap_or(id);
        let tables = s
            .things
            .iter()
            .map(|t| (now(t.id) as u128, &t.data))
            .chain([(PLAYER, &s.player.data)]);
        for (who, v) in tables.filter(|t| !t.1.is_null()) {
            // The settings from the scene are in the saved table already.
            if let Err(e) =
                super::data(&lua, &shared, who, Default::default).and_then(|t| r.fill(&t, v))
            {
                self.problem(
                    None,
                    format!("what an object has kept could not be read: {}", short(&e)),
                );
            }
        }
        let mut left: Vec<&ScriptState> = s.scripts.iter().collect();
        for i in 0..self.instances.len() {
            let n = &self.instances[i];
            if n.stopped {
                continue;
            }
            let mine = left
                .iter()
                .position(|s| s.file == n.file && s.object.map(now) == n.object)
                .map(|at| left.remove(at));
            if let Some(m) = mine {
                // What touched it then has been told already.
                self.instances[i].touching = m
                    .touching
                    .iter()
                    .map(|w| w.map_or(PLAYER, |id| now(id) as u128))
                    .collect();
            }
            let Some(f) = self.instances[i].loaded.clone() else {
                continue;
            };
            match r.value(mine.map_or(&Json::Null, |m| &m.state)) {
                Ok(v) => self.call(i, &f, v),
                Err(e) => self.fail(i, &e),
            }
        }
    }

    pub fn send(&mut self, name: &str, value: &str) {
        if let Ok(s) = self.lua.create_string(value) {
            self.shared
                .messages
                .borrow_mut()
                .push((name.into(), Value::String(s)));
        }
    }
}

/// The second part of `load_scene`.
pub fn way(t: &Table) -> mlua::Result<Way> {
    Ok(Way {
        keep: t.get::<Option<bool>>("keep")?.unwrap_or(false),
        at: t
            .get::<Option<Vector>>("at")?
            .map(from_lua)
            .transpose()?
            .map(|v: Vec3| v.to_array()),
        yaw: t.get::<Option<f32>>("yaw")?.map(finite).transpose()?,
    })
}

fn slot(name: &str) -> mlua::Result<String> {
    crate::assets::plain_name(name)
        .map(str::to_lowercase)
        .map_err(lua_error)
}

/// The part of `input` that knows about actions and gamepads.
pub fn input(lua: &Lua, game: &Shares, input: &Table) -> mlua::Result<()> {
    let gm = game.clone();
    input.set(
        "down",
        lua.create_function(move |_, name: mlua::LuaString| {
            Ok(gm.borrow().world.input.is_down(&name.to_str()?))
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "pressed",
        lua.create_function(move |_, name: mlua::LuaString| {
            Ok(gm.borrow().world.input.was_pressed(&name.to_str()?))
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "amount",
        lua.create_function(move |_, name: mlua::LuaString| {
            Ok(gm.borrow().world.input.amount(&name.to_str()?))
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "label",
        lua.create_function(move |_, name: String| {
            let i = &gm.borrow().world.input;
            Ok(if crate::controls::is_button(&name) {
                crate::controls::button_words(&name, i.maker)
            } else {
                i.words(&name)
            })
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "gamepad",
        lua.create_function(move |_, ()| Ok(gm.borrow().world.input.with_pad))?,
    )?;
    let gm = game.clone();
    input.set(
        "actions",
        lua.create_function(move |lua, ()| {
            let (controls, maker) = (
                gm.borrow().world.store.controls(),
                gm.borrow().world.input.maker,
            );
            controls
                .actions
                .iter()
                .map(|a| {
                    let t = lua.create_table()?;
                    t.set("name", a.name.as_str())?;
                    t.set("label", a.label.as_str())?;
                    t.set("key", controls.words(&a.name, false, maker))?;
                    t.set("button", controls.words(&a.name, true, maker))?;
                    Ok(t)
                })
                .collect::<mlua::Result<Vec<Table>>>()
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "rebind",
        lua.create_function(move |_, (action, pad): (String, Option<bool>)| {
            let i = &mut gm.borrow_mut().world.input;
            let pad = pad.unwrap_or(i.with_pad);
            i.catch(&action, pad).map_err(lua_error)
        })?,
    )?;
    let gm = game.clone();
    input.set(
        "reset",
        lua.create_function(move |_, ()| {
            gm.borrow().world.store.reset_controls();
            Ok(())
        })?,
    )
}

pub fn prepare(lua: &Lua, game: &Shares, shared: &Rc<Shared>) -> mlua::Result<()> {
    let g = lua.globals();
    let save = lua.create_table()?;
    let gm = game.clone();
    save.set(
        "write",
        lua.create_function(move |_, (name, o): (String, Option<Table>)| {
            let (slot, label) = (
                slot(&name)?,
                o.map(|o| o.get::<Option<String>>("label"))
                    .transpose()?
                    .flatten()
                    .unwrap_or_default(),
            );
            let w = &mut gm.borrow_mut().world;
            // Only the last one counts if a script asks twice in one step.
            w.wishes
                .retain(|w| !matches!(w, Wish::Save { slot: s, .. } if *s == slot));
            if w.wishes.len() >= 100 {
                return Err(lua_error("too many games are saved at once"));
            }
            w.wishes.push(Wish::Save { slot, label });
            Ok(())
        })?,
    )?;
    let gm = game.clone();
    save.set(
        "load",
        lua.create_function(move |_, name: String| {
            let slot = slot(&name)?;
            let w = &mut gm.borrow_mut().world;
            let there = w.store.exists(&slot)
                || w.wishes
                    .iter()
                    .any(|w| matches!(w, Wish::Save { slot: s, .. } if *s == slot));
            if there {
                w.wishes.push(Wish::Load(slot));
            }
            Ok(there)
        })?,
    )?;
    let gm = game.clone();
    save.set(
        "exists",
        lua.create_function(move |_, name: String| {
            Ok(gm.borrow().world.store.exists(&slot(&name)?))
        })?,
    )?;
    let gm = game.clone();
    save.set(
        "delete",
        lua.create_function(move |_, name: String| {
            gm.borrow()
                .world
                .store
                .delete(&slot(&name)?)
                .map_err(lua_error)
        })?,
    )?;
    let gm = game.clone();
    save.set(
        "list",
        lua.create_function(move |lua, ()| {
            let all = gm.borrow().world.store.list();
            all.into_iter()
                .map(|s| {
                    let t = lua.create_table()?;
                    (
                        t.set("slot", s.slot)?,
                        t.set("label", s.label)?,
                        t.set("scene", s.scene)?,
                    );
                    (
                        t.set("played", s.played)?,
                        t.set("time", s.time)?,
                        t.set("broken", s.broken)?,
                    );
                    Ok(t)
                })
                .collect::<mlua::Result<Vec<Table>>>()
        })?,
    )?;
    let gm = game.clone();
    save.set(
        "played",
        lua.create_function(move |_, ()| Ok(gm.borrow().world.session.played))?,
    )?;
    let kept = lua.create_table()?;
    let before = game.borrow().world.session.data.clone();
    Reader {
        lua,
        game,
        shared,
        ids: &HashMap::new(),
    }
    .fill(&kept, &before)?;
    shared.data.borrow_mut().insert(KEPT, kept.clone());
    save.set("data", kept)?;
    g.set("save", save)?;

    let settings = lua.create_table()?;
    let gm = game.clone();
    settings.set(
        "get",
        lua.create_function(move |lua, (name, usual): (String, Option<Value>)| {
            let own = gm.borrow().world.store.setting(&name);
            own.map_or(Ok(usual.unwrap_or(Value::Nil)), |v| lua.to_value(&v))
        })?,
    )?;
    let gm = game.clone();
    settings.set(
        "set",
        lua.create_function(move |lua, (name, value): (String, Value)| {
            let v = match &value {
                Value::Nil => Json::Null,
                Value::Boolean(_) | Value::Integer(_) | Value::String(_) => {
                    lua.from_value(value)?
                }
                Value::Number(n) if n.is_finite() => json!(n),
                _ => {
                    return Err::<(), Error>(lua_error(
                        "a setting is a number, a text, or true or false",
                    ));
                }
            };
            let store = gm.borrow().world.store.clone();
            if name.is_empty()
                || name.len() > 60
                || store.settings().len() >= 500 && store.setting(&name).is_none()
            {
                return Err(lua_error(format!("'{name}' can't be kept as a setting")));
            }
            store.set_setting(&name, v);
            Ok(())
        })?,
    )?;
    g.set("settings", settings)?;

    let gm = game.clone();
    g.set(
        "rumble",
        lua.create_function(
            move |_, (strength, seconds, fine): (f32, Option<f32>, Option<f32>)| {
                let strength = finite(strength)?.clamp(0.0, 1.0);
                let fine = finite(fine.unwrap_or(strength))?.clamp(0.0, 1.0);
                gm.borrow_mut().world.rumble = Some([
                    strength,
                    fine,
                    finite(seconds.unwrap_or(0.2))?.clamp(0.0, 5.0),
                ]);
                Ok(())
            },
        )?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::controls::Controls;
    use crate::play::{Before, Play};
    use crate::player::Input;
    use crate::save::{Session, Store, Way, Wish, tests::Folder};
    use crate::scene::{Object, Scene};
    use crate::world::STEP;
    use glam::{Vec2, Vec3};
    use std::path::Path;
    use std::rc::Rc;

    fn run(p: &mut Play, seconds: f32, input: Input) {
        (0..(seconds / STEP) as usize).for_each(|_| p.update(STEP * 1.0001, input));
    }
    fn ask(p: &mut Play, code: &str) -> String {
        p.run(code)
            .unwrap()
            .to_string()
            .trim_matches('"')
            .to_string()
    }
    fn log(p: &Play) -> String {
        p.game()
            .log
            .lines
            .iter()
            .map(|l| l.1.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn floor() -> Scene {
        let mut s = Scene::default();
        s.add(Object {
            name: "Floor".into(),
            position: [0.0, -0.5, 0.0],
            size: [60.0, 1.0, 60.0],
            ..Default::default()
        });
        s
    }
    fn thing(name: &str, script: Option<&str>, at: [f32; 3]) -> Object {
        Object {
            name: name.into(),
            script: script.map(Into::into),
            position: at,
            size: [0.5; 3],
            ..Default::default()
        }
    }

    const RULES: &str = "
        local found, seen = 0, {}
        for i = 1, 3 do spawn{name='Helper ' .. i, position=vec(10 + i, 1, 0), size=vec(1, 1, 1)} end
        on('coin', function(v) found += v end)
        function saving() return {found=found, seen=seen, [7]='seven', list={1, 2, vec(3, 4, 5)}, me=player, box=find('Box')} end
        function loaded(s)
            if not s then print('nothing') return end
            found, seen = s.found, s.seen
            print(found, s[7], s.list[3].y, s.me == player, s.box.name)
        end
        on('found', function() print('found', found) end)";

    #[test]
    fn a_game_goes_on_exactly_where_it_was_saved() {
        let f = Folder::new("whole");
        let scripts = f.0.join("scripts");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("game.luau"), RULES).unwrap();
        std::fs::write(scripts.join("bomb.luau"), "local left = 5\nfunction update(dt) left -= dt end\nfunction saving() return left end\nfunction loaded(l) left = l self.data.left = l end").unwrap();
        let mut scene = floor();
        scene.scripts = vec!["game".into()];
        scene.add(thing("Coin", Some("coin"), [0.0, 1.0, -2.0]));
        scene.add(thing("Coin", Some("coin"), [0.0, 1.0, -20.0]));
        scene.add(Object {
            size: [1.0; 3],
            position: [5.0, 3.0, 5.0],
            dynamic: true,
            ..thing("Box", None, [0.0; 3])
        });
        scene.add(thing("Lamp", None, [-5.0, 1.0, 0.0]));
        let store = Rc::new(f.store());
        let before = |session| Before {
            store: store.clone(),
            session,
            ..Default::default()
        };
        let mut p = Play::after(before(Session::default()), &scene, Rc::default(), &scripts);
        run(
            &mut p,
            1.0,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        ask(&mut p, "find('Lamp').tint = '#ff0000' find('Lamp').effect = 'torch' find('Box').effect = 'explosion' find('Lamp').size = vec(2, 2, 2) find('Helper 2'):destroy()
            spawn{name='Bomb', script='bomb', position=vec(-3, 1, -3)} player.data.keys = {gate=true} save.data.level = 4
            save.data.odd = print find('Helper 1').position = vec(1, 9, 1) find('Box').velocity = vec(0, 6, 0)");
        run(
            &mut p,
            0.5,
            Input {
                walk: Vec2::X,
                ..Default::default()
            },
        );
        ask(&mut p, "save.write('Slot1', {label='By the lake'})");
        assert_eq!(
            p.game().world.wishes,
            [Wish::Save {
                slot: "slot1".into(),
                label: "By the lake".into()
            }]
        );
        p.save("slot1", "By the lake", "lake", &scene).unwrap();
        assert!(
            log(&p).contains("save.data holds a function"),
            "{}",
            log(&p)
        );
        let state = |p: &mut Play| {
            let code = "local t = {} for _, n in {'Box', 'Lamp', 'Helper 1', 'Bomb'} do local o = find(n) table.insert(t, tostring(o.position)) table.insert(t, tostring(o.size) .. tostring(o.tint)) end
                return table.concat(t, ' ') .. #find_all('Coin') .. #find_all('Helper') .. tostring(player.data.keys.gate) .. save.data.level .. ' ' .. string.format('%.3f', time())";
            let (things, speed) = (
                ask(p, code),
                ask(p, "return string.format('%.2f', find('Box').velocity.y)"),
            );
            let g = p.game();
            (things, g.player.feet(), g.player.velocity, speed)
        };
        let was = state(&mut p);
        assert!(
            was.0.contains("#ff0000") && was.0.contains("12true4"),
            "{}",
            was.0
        );

        let saved = store.read("slot1").unwrap();
        assert_eq!(
            (saved.scene(), store.list()[0].label.as_str()),
            ("lake", "By the lake")
        );
        assert!((store.list()[0].played - 1.5).abs() < 0.02);
        let mut q = Play::after(before(saved.session), &scene, Rc::default(), &scripts);
        q.restore(&saved.state, &scene, None);
        let is = state(&mut q);
        assert_eq!((&was.0, &was.3), (&is.0, &is.3));
        let burning: Vec<_> = q
            .game()
            .world
            .show
            .playing
            .iter()
            .map(|p| (p.start.on, p.effect.endless))
            .collect();
        assert!(
            burning.iter().any(|b| b.1),
            "the torch went out: {burning:?}"
        );
        assert!(
            was.1.distance(is.1) < 1e-3 && was.2.distance(is.2) < 1e-3,
            "{was:?} {is:?}"
        );
        assert!(log(&q).contains("1 seven 4 true Box"), "{}", log(&q));
        assert!(
            (ask(&mut q, "return find('Bomb').data.left")
                .parse::<f32>()
                .unwrap()
                - 4.5)
                .abs()
                < 0.03
        );
        // Both games go on in the same way.
        for g in [&mut p, &mut q] {
            run(g, 1.0, Input::default());
        }
        let (a, b) = (state(&mut p), state(&mut q));
        assert!(a.1.distance(b.1) < 0.01, "{a:?} {b:?}");
        assert_eq!(q.game().log.errors, 0, "{}", log(&q));
        // Saved once more, it is the same game.
        q.save("two", "", "lake", &scene).unwrap();
        assert_eq!(store.read("two").unwrap().state.gone, saved.state.gone);
    }

    #[test]
    fn land_and_far_things_are_saved_too() {
        let f = Folder::new("land");
        let mut scene = Scene {
            load_distance: 60.0,
            ..Default::default()
        };
        crate::land::apply(
            &mut scene,
            &serde_json::json!({ "do": "make", "shape": "hills", "size": 512 }),
        )
        .unwrap();
        scene.add(thing("Far", None, [200.0, 90.0, 0.0]));
        scene.add(Object {
            dynamic: true,
            ..thing("Ball", None, [-200.0, 90.0, 0.0])
        });
        let store = Rc::new(f.store());
        let before = || Before {
            store: store.clone(),
            ..Default::default()
        };
        let mut p = Play::after(before(), &scene, Rc::default(), &f.0);
        run(&mut p, 0.2, Input::default());
        p.save("before", "", "land", &scene).unwrap();
        assert!(
            store.read("before").unwrap().state.land.is_none(),
            "land that nobody has changed is not written"
        );
        ask(
            &mut p,
            "land.change{how='lower', at={20, 0}, radius=5, amount=3} find('Far').position = vec(210, 80, 0) find('Far').tint = '#ff0000'",
        );
        run(&mut p, 0.2, Input::default());
        let code = "return string.format('%.2f %.2f', land.height(20, 0), land.height(100, 100)) .. tostring(find('Far').position) .. tostring(find('Far').tint) .. tostring(find('Ball').position)";
        let was = ask(&mut p, code);
        p.save("after", "", "land", &scene).unwrap();
        let size = serde_json::to_string(&store.read("after").unwrap().state.land)
            .unwrap()
            .len();
        assert!((1000..200_000).contains(&size), "{size}");
        let mut q = Play::after(before(), &scene, Rc::default(), &f.0);
        assert_ne!(ask(&mut q, code), was);
        q.restore(&store.read("after").unwrap().state, &scene, None);
        run(&mut q, 0.1, Input::default());
        assert_eq!(ask(&mut q, code), was);
        // What was saved is solid as well.
        let solid = "return string.format('%.1f', raycast(vec(20, 200, 0), vec(0, -1, 0), 400).position.y - land.height(20, 0))";
        assert_eq!(ask(&mut q, solid).trim_start_matches('-'), "0.0");
    }

    #[test]
    fn a_saved_game_fits_a_scene_that_was_changed_since() {
        let f = Folder::new("changed");
        let store = Rc::new(f.store());
        let mut scene = floor();
        let door = scene.add(thing("Door", None, [3.0, 1.0, 0.0]));
        let wall = scene.add(thing("Wall", None, [4.0, 1.0, 0.0]));
        let before = || Before {
            store: store.clone(),
            ..Default::default()
        };
        let mut p = Play::after(before(), &scene, Rc::default(), Path::new("no-scripts"));
        ask(
            &mut p,
            "find('Door').position = vec(3, 5, 0) local a = spawn{name='Ghost', position=vec(0, 3, 0)} player.data.ghost = a",
        );
        run(&mut p, 0.1, Input::default());
        let state = p.snapshot(&scene);
        // The game has got a new tower with the number of the ghost, no wall any more, and a wider door.
        scene.objects.retain(|o| o.id != wall);
        let tower = scene.add(thing("Tower", None, [9.0, 1.0, 0.0]));
        scene.get_mut(door).unwrap().size = [2.0; 3];
        let mut q = Play::after(before(), &scene, Rc::default(), Path::new("no-scripts"));
        ask(&mut q, "return 1");
        q.restore(&state, &scene, None);
        assert_eq!(
            ask(
                &mut q,
                "return player.data.ghost.name .. find('Tower').position.x .. tostring(find('Wall')) .. find('Door').size.x .. find('Door').position.y"
            ),
            "Ghost9nil25"
        );
        assert!(tower > 0 && log(&q).is_empty(), "{}", log(&q));
    }

    #[test]
    fn scenes_can_stay_as_they_were_left() {
        let f = Folder::new("kept");
        let store = Rc::new(f.store());
        let (mut town, house) = (floor(), floor());
        town.add(thing("Coin", Some("coin"), [0.0, 1.0, -2.0]));
        town.add(thing("Gate", Some("door"), [0.0, 1.0, 9.0]));
        let go = |before, s: &Scene| Play::after(before, s, Rc::default(), Path::new("no-scripts"));
        let mut p = go(
            Before {
                store: store.clone(),
                ..Default::default()
            },
            &town,
        );
        run(
            &mut p,
            1.0,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        ask(
            &mut p,
            "save.data.friends = {'Mia'} load_scene('house', {keep=true})",
        );
        let (name, way) = p.game_mut().world.next_scene.take().unwrap();
        assert!(name == "house" && way.keep);
        let mut h = go(p.leave(&way, "town", &town), &house);
        h.arrive(&way);
        assert_eq!(ask(&mut h, "return save.data.friends[1]"), "Mia");
        ask(&mut h, "load_scene('town', {at=vec(4, 0, 4), yaw=90})");
        let way = h.game_mut().world.next_scene.take().unwrap().1;
        let mut before = h.leave(&way, "house", &house);
        assert!(before.session.kept.len() == 1 && before.session.played > 0.9);
        let state = before.session.kept.remove("town").unwrap();
        let mut p = go(before, &town);
        p.restore(&state, &town, Some(&way));
        assert!(p.game().player.feet().distance(Vec3::new(4.0, 0.02, 4.0)) < 0.01);
        assert_eq!(ask(&mut p, "return #find_all('Coin')"), "0");
        run(&mut p, 0.2, Input::default());
        assert_eq!(p.game().log.errors, 0, "{}", log(&p));
        let _ = Way::default();
    }

    #[test]
    fn scripts_ask_for_actions_and_settings() {
        let f = Folder::new("input");
        let store = Rc::new(Store::new(
            crate::save::Place::editor(&f.0, None),
            Controls::default(),
        ));
        let mut p = Play::after(
            Before {
                store: store.clone(),
                ..Default::default()
            },
            &floor(),
            Rc::default(),
            Path::new("no-scripts"),
        );
        p.game_mut().world.input.press("pad_x", true);
        assert_eq!(
            ask(
                &mut p,
                "return tostring(input.pressed('use')) .. tostring(input.down('e')) .. input.label('use') .. tostring(input.gamepad())"
            ),
            "truefalseXtrue"
        );
        p.game_mut().world.input.press("e", true);
        assert_eq!(
            ask(
                &mut p,
                "return input.label('use') .. input.amount('use') .. #input.actions()"
            ),
            "E113"
        );
        ask(
            &mut p,
            "settings.set('volume', 0.5) settings.set('name', 'Mia') input.rebind('use')",
        );
        p.game_mut().world.input.press("f", true);
        assert_eq!(
            ask(
                &mut p,
                "return input.label('use') .. settings.get('name') .. settings.get('volume') .. settings.get('other', 3)"
            ),
            "FMia0.53"
        );
        assert_eq!(store.taste().volume, 0.5);
        ask(
            &mut p,
            "input.reset() settings.set('name') camera.shake(1) rumble(0.5, 1)",
        );
        assert_eq!(
            (store.setting("name"), p.game().world.rumble),
            (None, Some([0.5, 0.5, 1.0]))
        );
        assert_eq!(
            ask(
                &mut p,
                "return tostring(pcall(settings.set, 'x', {})) .. tostring(save.load('none')) .. #save.list()"
            ),
            "falsefalse0"
        );
    }
}

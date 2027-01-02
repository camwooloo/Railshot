//! Game rules in Luau, the fast and sandboxed kind of Lua.
//!
//! A script is a file in the project's `scripts` folder. It runs for one object or for the whole
//! scene, 120 times a second, however many frames are drawn. Scenes without scripts pay nothing.
//! Scripts can't reach files, the network or other programs. `GUIDE` is what AI tools read first.

use crate::assets::plain_name;
use crate::discord::{News, Party, Shown};
use crate::doc::patched;
use crate::nav::{Goal, Room, State};
use crate::play::Game;
use crate::scene::{Object, Rgb};
use crate::world::{How, PLAYER, Sound, Text, reach};
use glam::{Vec2, Vec3};
use mlua::{
    Error, Function, Lua, LuaSerdeExt, MetaMethod, Table, UserData, UserDataFields,
    UserDataMethods, Value, Variadic, Vector, VmState,
};
use rapier3d::prelude::SharedShape;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

mod keep;

/// A script that takes longer than this in one go is stopped, so that the engine never hangs.
const TIME_LIMIT: Duration = Duration::from_millis(500);
const MEMORY_LIMIT: usize = 512 << 20;
const LOG_LINES: usize = 500;

/// The guide with the names of all built-in sounds.
pub fn guide() -> String {
    let line = |s: &crate::sound::Info| {
        format!(
            "  {:<14}{}{}\n",
            s.name,
            s.about,
            if s.endless { " (endless)" } else { "" }
        )
    };
    let ready: String = crate::ready::ALL
        .iter()
        .map(|r| format!("  {:<12}{}\n", r.name, r.about()))
        .collect();
    format!("{GUIDE}\nREADY-MADE SCRIPTS\n  They need no file: use them by name, and give settings in the object's `data`. Add \"rules\" to the scene's scripts
  to count, show and win. To change one, read it with read_script and save it under the same name with write_script.
{ready}\nBUILT-IN SOUNDS\n{}", crate::sound::SOUNDS.iter().map(line).collect::<String>())
}

const GUIDE: &str = r##"Scripts are Luau. Save one with write_script, then attach it with change_scene:
an object's `script` field runs it for that object, and op "scene" with `scripts: [..]` runs it for the whole scene.
Every object with a script gets its own copy, with its own variables.

FUNCTIONS THE ENGINE CALLS (all optional)
  function start()         once, when playing starts
  function update(dt)      120 times a second, dt is 1/120. Multiply speeds by dt
  function touched(other)  something begins to touch this object: another object, or `player`
  function untouched(other)
  Objects with solid=false still notice touches, so use them for coins and pickups.
  An object with shape "none" works as an invisible zone of its size.

NUMBERS  Metres and degrees, Y is up. vec(x, y, z) makes a vector. It has .x .y .z, + - * /, and
  vector.magnitude(v), vector.normalize(v), vector.dot(a, b), vector.cross(a, b). Vectors can't be changed in
  part: write self.position += vec(0, 1, 0), not self.position.y += 1.

OBJECTS  `self` is the object the script belongs to (nil in a scene script).
  find("Door") first object with that name, or nil.   find_all("Coin") all whose name starts with it.
  get(12) by id.   spawn{name="Ball", shape="sphere", position=vec(0,3,0), size=vec(1,1,1), dynamic=true}
  spawn takes the same fields as change_scene, and returns the new object.
  Read and set: o.position o.rotation o.size o.visible o.solid o.tint ("#ff8800" or nil) o.glow o.light (its strength)
                o.velocity (loose objects)
  Read only:    o.id o.name o.exists
  o.data        a table to keep anything in. Other scripts can read and change it. It starts with the object's `data`
                from change_scene, so one script can serve many objects with different settings
  o:move_to(v)  place it there at once. Setting o.position moves it smoothly, and carries a player who stands on it
  o:point(v)    where a point of it is in the world, measured from its middle
  o:hold(place, turn, point)  keeps it in front of the camera, such as a torch or a tool in the hand: place is right, up and ahead
                in metres, turn is pitch, yaw and roll, point is what of it sits there (its middle without that). It needs solid=false.
                Call it again to move it in the view. o:hold() lets go
  o:push(v)     a push in kg m/s, for loose objects    o:look_at(v)    o:destroy()

ANIMATION  Imported characters stand, walk, run, jump and fall by themselves, by how they are moved and by the names of
  their animations (list_models shows them). So move them with o.position, turn them with o:look_at, and that is enough.
  o:animate("Wave")     plays one to its end over that, and returns its seconds. For attacks, greetings and hits.
                        o:animate("Death", {hold=true}) stays in the last pose, {speed=1.5} plays it faster
  o.animation = "Sit"   plays one again and again until it is nil again. "none" keeps still
  o:rest()              ends what o:animate has started.   o.playing is the name of what plays now, o.animations a list
  o.face = "smile"      shows a face of characters that have several (o.faces lists them), until it is nil again.
                        Built-in characters have smile, happy, angry, sad, surprised and shout,
                        for o:animate the movements Wave, Strike, Smash, Dodge, Hurt, Cast and Defeat (with {hold=true}),
                        and the poses Ready, Glance, Crossed and Kneel for o.animation
                        Without that they blink by themselves, and built-in characters change their mood for a moment now and then
  o:fall(push)          lets a 3D character go limp: physics moves the whole body, pushed by a vector in m/s, or nothing.
                        They lie where they fall (o.fallen is true, o.position follows) until o:get_up(), which returns
                        how many seconds it takes. o:move_to(v) puts them somewhere else, standing at once.
                        For hits: o:fall(vector.normalize(o.position - from) * 5 + vec(0, 2, 0)). It works on the player's body too.
                        People need bones with usual names, as from Mixamo, Blender, Unreal or make_character
  Feet fit stairs and slopes by themselves when the scene's `feet` setting is on, as it is in new scenes.
  To show the player as such a character, give the player's `body` setting the id of the object.

WALKING  Characters find their own way: around walls, up stairs, through doors that open, and past each other. Nothing has to be
  prepared, and levels may change while playing. Use it for enemies, animals, villagers and friends.
  o:walk_to(target, {speed=3, near=1})  go to a place, an object or `player`, and keep following that until told otherwise.
                        near is how close is close enough. Call it as often as you like
  o.walking             "walking", "arrived", "stuck" (no way leads there, and they stand as near as they can get), or nil
  o:stop_walking()      o:watch(target) keeps facing it, also while walking elsewhere. o:watch() ends that
  o:shove(vec(0,2,6))   a push that fades, for hits. It never goes through walls.   o.feet is where they stand, o.tall how tall they are
  o:sees(target, {far=18, angle=140})   whether nothing stands in between. angle is how wide they look. player or an object
  o:find_cover(target, {far=12})        {hide, peek}: a place nearby where target can't see them, and a step beside it to look out. Or nil
  find_way(from, to, {radius=0.3, height=1.8})   {points, length, whole}. whole is false if it can't be reached. For testing levels

ENEMIES  The ready-made script `enemy` does all of this: put it on a character, and give settings in `data`. See READY-MADE SCRIPTS.
  `hero` on the player's own body lets the player hit back. Both talk in messages, which your own scripts can use too:
  send("hit", {object=id, damage=20, from=position, by="player"})   hurts an enemy or a friend with the script enemy
  send("noise", {position=p, loud=15})   enemies within so many metres come and look
  on("beaten", ...)  somebody was beaten   on("spotted", function(id) ... end)  an enemy has seen someone
  on("enemies_left", function(n) ... end)  how many of the enemies are left, whenever that changes. 0 opens a gate, or wins the game

PLAYER   player.position (feet) player.velocity player.yaw player.pitch player.on_ground player.enabled
         player.facing (where the body looks, in degrees like yaw) player.body (the object that shows the player, or nil)
         player.exists, player.data. Compare with other == player.
INPUT    input.down("use") held now, input.pressed("use") since the last step, input.amount("use") from 0 to 1, how far a stick or
         trigger is pushed. Use the names of actions: they work with keyboard, mouse and gamepad, and players can change their buttons.
         Every game has move_forward move_back move_left move_right jump run look_up look_down look_left look_right, which the player
         obeys by itself, and use (E, X), primary (left mouse button, right trigger), secondary (right mouse button, left trigger).
         set_controls adds more, such as "dodge" or "open_map". Keys work too, but only for those who have that key:
         a-z 0-9 space shift ctrl alt tab enter escape up down left right mouse1 mouse2 mouse3 pad_a pad_b pad_x pad_y pad_up and others.
         input.label("use") is what to press now, "E" or "X": write text("hint", `Press {input.label("use")}`), never a fixed key.
         input.pointer() returns two vectors: where the camera is, and the direction through the mouse pointer or the right stick.
         input.gamepad() tells whether the gamepad was used last. rumble(0.6, 0.3) shakes it: strength, seconds. camera.shake does that too.
         For a page of controls: input.actions() lists {name, label, key, button}, input.rebind("jump") gives it the next key or
         button that is pressed (Escape leaves it), input.reset() brings the usual ones back. Changes are kept by themselves.
SOUND    sound("coin") plays a built-in sound, or a wav, ogg, mp3 or flac file from the project's sounds folder by its name.
         sound("hit/metal", {at=self.position, volume=0.8, pitch=1.2}) comes from a place, and gets quieter with distance.
         sound("music", {loop=true, volume=0.4}) goes on until stop_sound("music").
         music("ember-ruins", {volume=0.8, fade=2}) changes the music over to a piece, music() ends it. Only one plays at a time.
         voice("pocket-robot", "look") lets a voice say one of its lines for that moment, with its words on the screen, and gives back the words
         or nil. {always=true} skips its chance and its pause, {at=...} lets it come from a place. Any name can be a moment. list_skins with kind voice.
         Pieces made in the studio play by their names, both as sounds and as music. sound_guide tells how to make them.
         Steps, jumps, landings, falling objects and the weather are heard without any script. The scene's `sound` settings
         are volume, movement, impacts, ambience ("auto", "none", or an endless sound such as "city"), music (the name of
         a piece, which plays from the start) and music_volume.
         For a satisfying game, give every action of the player a sound, and small things a pitch that rises with each one.
CAMERA   camera.shake(0.5) shakes the view for a moment, from 0.1 for a bump to 1 for an explosion.
         camera.set(eye, target) takes over the view, camera.release() gives it back, camera.fov
         camera.position and camera.direction tell where it is.
CUTSCENES  cutscene("intro") plays a cutscene of the scene and returns its seconds, cutscene() ends it. The player stands still
         meanwhile. on("cutscene_start", function(name) ... end) and on("cutscene_end", function(name) ... end) tell of it, also
         after it was skipped, and its own events arrive as messages. cutscene_guide tells how to make one.
EFFECTS  effect("explosion", position) plays a visual effect: fire, smoke, magic, lightning. list_effects names all that are
         ready, and effect_guide tells how to make others. Its sound, its light and the shake of the view come along.
         effect("campfire", o) or effect("healing", player) goes along with an object or the player, until it is stopped.
         A third part changes it: {size=2, color="#66ff88" (its hue), turn=vec(0, 90, 0) in degrees,
           along=direction (what is up in the effect points there, for jets and sparks that fly off a wall),
           to=position or object (where beams and lightning end), up=1 (metres above), speed=1.5, sound=false}
         It returns a handle: local e = effect("portal", vec(0, 1, 0))   e:stop() lets it burn out   e:move_to(v)
           e.playing is false once it is gone, e.position, e.size and e.to can be set
         o.effect = "torch" gives an object an effect of its own, and nil ends it. An object's `effect` can also be set with
         change_scene, so torches and fires need no script at all.
         burst(position, {count=12, speed=3, size=0.07, color="#ffd24a"}) throws a few simple bright sparks.
WORLD    raycast(from, direction, distance) returns nil or {object, position, normal, distance, land}. object can be player.
         It is nil where the ray met the land, and land is true then
         time() seconds since the start.   load_scene("name")
         load_scene("house", {keep=true, at=vec(2, 0, 1), yaw=90}) keeps the scene that is left as it is now, for when the player comes
         back to it, and puts the player at a place. Without at they start at the spawn.
LAND     For scenes with land (the op "land" of change_scene). land.height(x, z) is the height of the ground, or nil beyond the edge.
         land.normal(x, z) is the way it faces, land.layer(x, z) what it is made of: "grass", "earth", "rock", "sand", "snow".
         land.change{how="lower", at={x, z}, radius=4, amount=1.5} digs while playing, with the fields of the op and how for "do".
         What has changed goes into saved games.
         With the scene's load_distance, objects far from the player sleep: they aren't drawn or solid, and their update waits.
         find, get and o.data still work on them, and they wake as the player comes near. Scene scripts always run.
SAVING   save.write("slot1", {label="By the lake"}) saves the whole game: the scene, the player, every object that has moved, changed,
         gone or been made, every o.data and player.data, and save.data. save.load("slot1") goes on with it, false if there is none.
         save.list() returns {slot, label, scene, played (seconds), time (for os.date), broken}, the newest first. save.exists(slot)
         save.delete(slot) save.played(). For saving by itself: every(60, function() save.write("auto") end), or the ready-made
         script checkpoint with data {saves=true}. on("saved", function(slot) ... end) comes when it is safely written, on("loaded", ..) after loading.
         save.data         a table for the story, money and the like. It goes along to every scene, and into saved games
         Variables of a script are not saved by themselves. Two functions do that, both optional:
         function saving() return {open=open, hits=hits} end     what to keep: numbers, texts, vectors, tables, objects, player
         function loaded(s) if s then open, hits = s.open, s.hits end end
           runs after start() once everything is back in its place, with s nil if nothing was kept. Write texts on the screen again
           here. Texts, timers from `after`, sounds and the camera of camera.set are not kept.
SETTINGS settings.get("volume", 1) settings.set("volume", 0.5) keep what the player chooses, for all saved games: numbers, texts, true or false.
         The engine obeys volume, music_volume, mouse_speed, stick_speed (1 is normal), rumble (0 to 1) and invert_look. Other names are yours.
SCREEN   text("score", "Coins: 3", {x=0.5, y=0.1, size=32, color="#ffffff"}) shows words, x and y go from 0 to 1.
         text("score") takes them away.
MENUS    Title screens, pause menus, health bars, inventories and shops are screens, made with write_menu. menu_guide tells how.
         menu.show("inventory") opens one, menu.hide("inventory") closes it, menu.hide() closes all menus, menu.showing("shop")
         menu.set("health", 80) gives a value to every screen that shows {health} or has a bar for it. It may be a number, words,
           true or false, or a list of tables such as {{name="Rope", icon="bag", count=2}}. menu.set{a=1, b=2} sets several.
         menu.get("health") reads one. "setting:volume" and others are the player's own settings.
         menu.change("shop", "title", {text="Closed", color="bad"}) changes an element, with the fields of change_menu
         menu.show("rank-up", {badge="rank-gold", rank_title="Gold"}) plays an animated badge. badge_guide tells how to make more.
         menu.badge("rank-gold") tells whether there is a badge with that name.
         on("press", function(p) ... end)     p.screen, p.id, p.value, and p.index and p.item for an entry of a list
         on("changed", function(c) ... end)   the player has moved a slider or switch: c.name, c.value
         A button with "do": ["send buy"] sends the message "buy" with its entry of the list: on("buy", function(item) ... end)
         While a menu that pauses is open, update and timers stand still, and messages still arrive.
DISCORD  What friends see, and invites. It needs an application id, which set_discord keeps for the project. Without one,
         and while no window is open, these do nothing. The game shows the name of the scene until it says more.
         discord.show{details="Level 3", state="Looking for a way out", image="cave", image_text="The cave",
           small_image="", small_image_text="", ends_in=90, buttons={{label="Website", url="https://..."}}}
         discord.party{id="room-7", size=2, max=4, code="secret"} shows the group and lets others join. discord.party() ends it.
           The code goes only to someone who joins. With a code, Discord shows no buttons.
         on("discord_join", function(code) ... end)      this player accepted an invite: bring them to the game with that code
         on("discord_request", function(who) ... end)    who.id, who.name asks to join. discord.answer(who.id, true) lets them
         discord.connected() tells whether Discord is there. Connecting the players themselves is up to the game.
TIMERS   after(2, function() ... end)   every(0.5, function() ... end)   both return a function that cancels them
MESSAGES send("door_open", anything)    on("door_open", function(anything) ... end)    between all scripts
LOG      print(...) goes to the log, which read_log returns. Errors land there too, with file and line, and stop only
         the script they happened in.

EXAMPLE  scripts/coin.luau, on an object with solid=false:
  local home = self.position
  function update(dt)
      self.rotation += vec(0, 90 * dt, 0)
      self.position = home + vec(0, math.sin(time() * 2) * 0.1, 0)
  end
  function touched(other)
      if other == player then
          send("coin", 1)
          self:destroy()
      end
  end
"##;

#[derive(Default)]
pub struct Log {
    pub lines: VecDeque<(f32, String)>,
    /// How many errors there were since the start.
    pub errors: u32,
}

impl Log {
    pub fn add(&mut self, time: f32, line: String) {
        if self.lines.len() >= LOG_LINES {
            self.lines.pop_front();
        }
        self.lines
            .push_back((time, line.chars().take(1000).collect()));
    }
}

struct Instance {
    file: String,
    /// The object it belongs to.
    object: Option<u32>,
    update: Option<Function>,
    touched: Option<Function>,
    untouched: Option<Function>,
    /// What it wants to keep in a saved game, and how it gets that back.
    saving: Option<Function>,
    loaded: Option<Function>,
    shape: Option<SharedShape>,
    touching: HashSet<u128>,
    stopped: bool,
}

struct Timer {
    left: f32,
    every: Option<f32>,
    call: Function,
    owner: usize,
    alive: Rc<Cell<bool>>,
}

/// What the functions inside Luau need besides the game.
#[derive(Default)]
struct Shared {
    timers: RefCell<Vec<Timer>>,
    listeners: RefCell<Vec<(String, Function, usize)>>,
    messages: RefCell<Vec<(String, Value)>>,
    data: RefCell<HashMap<u128, Table>>,
    /// Which script is running now.
    now: Cell<usize>,
    /// Objects with a script that were made while playing.
    born: RefCell<Vec<u32>>,
}

pub struct Scripts {
    lua: Lua,
    game: Rc<RefCell<Game>>,
    shared: Rc<Shared>,
    folder: PathBuf,
    instances: Vec<Instance>,
    files: HashMap<String, Option<SystemTime>>,
    deadline: Rc<Cell<Option<Instant>>>,
    /// Set for a game for Roblox. Then nothing else here runs.
    roblox: Option<crate::roblox::run::Hooks>,
    /// The files of its scripts.
    watched: Vec<(PathBuf, Option<SystemTime>)>,
}

type Shares = Rc<RefCell<Game>>;

fn lua_error(e: impl std::fmt::Display) -> Error {
    Error::runtime(e.to_string())
}
fn to_lua(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}
fn from_lua(v: Vector) -> mlua::Result<Vec3> {
    let v = Vec3::new(v.x(), v.y(), v.z());
    if v.is_finite() && v.abs().max_element() < 1.0e5 {
        Ok(v)
    } else {
        Err(lua_error(format!("{v} is not a usable vector")))
    }
}
fn finite(v: f32) -> mlua::Result<f32> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(lua_error("the number must not be infinite or nan"))
    }
}

/// The first line of an error, without Luau's internals.
fn short(e: &Error) -> String {
    let text = e.to_string();
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("unknown error");
    line.trim_start_matches("runtime error: ")
        .trim_start_matches("syntax error: ")
        .to_string()
}

/// An object in the running game, as scripts see it.
#[derive(Clone)]
struct Handle {
    id: u32,
    game: Shares,
    shared: Rc<Shared>,
}

impl Handle {
    fn read<R>(&self, f: impl FnOnce(&Object) -> R) -> mlua::Result<R> {
        self.game
            .borrow()
            .world
            .object(self.id)
            .map(f)
            .ok_or_else(|| self.gone())
    }
    fn write(&self, f: impl FnOnce(&mut Object)) -> mlua::Result<()> {
        let w = &mut self.game.borrow_mut().world;
        let i = w.at(self.id).ok_or_else(|| self.gone())?;
        f(&mut w.scene.objects[i]);
        w.changed = true;
        Ok(())
    }
    fn gone(&self) -> Error {
        lua_error(format!(
            "the object with the id {} does not exist any more",
            self.id
        ))
    }
    fn pose(&self) -> mlua::Result<(Vec3, glam::Quat)> {
        let g = self.game.borrow();
        g.world
            .at(self.id)
            .map(|i| g.world.things[i].new)
            .ok_or_else(|| self.gone())
    }
    fn place(&self, pos: Vec3, rot: glam::Quat, jump: bool) {
        self.game
            .borrow_mut()
            .world
            .set_pose(self.id, pos, rot, jump);
    }
    fn mover<R>(&self, f: impl FnOnce(&mut crate::world::Mover) -> R) -> mlua::Result<R> {
        let w = &mut self.game.borrow_mut().world;
        let i = w.at(self.id).ok_or_else(|| self.gone())?;
        w.things[i].mover.as_deref_mut().map(f).ok_or_else(|| {
            lua_error(
                "this object has no animations. Only imported models with a skeleton have some",
            )
        })
    }
    /// Names of the faces that its model can show.
    fn faces(&self) -> mlua::Result<Vec<String>> {
        let model = self.read(|o| o.model.clone())?;
        let g = self.game.borrow();
        let model = model
            .and_then(|m| g.world.library.find(&m))
            .map(|i| &g.world.library.models[i].1);
        Ok(model.map_or(vec![], |m| m.faces()))
    }
    fn body<R>(&self, f: impl FnOnce(&mut rapier3d::prelude::RigidBody) -> R) -> mlua::Result<R> {
        let w = &mut self.game.borrow_mut().world;
        let i = w.at(self.id).ok_or_else(|| self.gone())?;
        let body = w.things[i].body.and_then(|b| w.physics.bodies.get_mut(b));
        body.map(f).ok_or_else(|| {
            lua_error(
                "only objects with solid=true and dynamic=true can be pushed or have a velocity",
            )
        })
    }
}

/// What belongs to an object or the player. It begins with the settings from the scene.
fn data(
    lua: &Lua,
    shared: &Shared,
    key: u128,
    settings: impl FnOnce() -> BTreeMap<String, serde_json::Value>,
) -> mlua::Result<Table> {
    if let Some(t) = shared.data.borrow().get(&key) {
        return Ok(t.clone());
    }
    let t = lua.create_table()?;
    for (k, v) in settings() {
        // Nothing in Lua's own words, so that a script can test for it.
        if !v.is_null() {
            t.set(k, lua.to_value(&v)?)?;
        }
    }
    shared.data.borrow_mut().insert(key, t.clone());
    Ok(t)
}

impl UserData for Handle {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("id", |_, h| Ok(h.id));
        f.add_field_method_get("name", |_, h| h.read(|o| o.name.clone()));
        f.add_field_method_get("exists", |_, h| {
            let g = h.game.borrow();
            Ok(g.world.at(h.id).is_some() && !g.world.is_doomed(h.id))
        });
        f.add_field_method_get("position", |_, h| Ok(to_lua(h.pose()?.0)));
        f.add_field_method_set("position", |_, h, v: Vector| {
            h.place(from_lua(v)?, h.pose()?.1, false);
            Ok(())
        });
        f.add_field_method_get("feet", |_, h| {
            Ok(to_lua(
                h.game
                    .borrow()
                    .world
                    .feet_of(h.id)
                    .ok_or_else(|| h.gone())?,
            ))
        });
        f.add_field_method_get("tall", |_, h| {
            h.game.borrow().world.tall(h.id).ok_or_else(|| h.gone())
        });
        f.add_field_method_get("walking", |_, h| {
            let g = h.game.borrow();
            Ok(g.world
                .nav
                .walkers
                .get(&h.id)
                .filter(|w| w.goal.is_some())
                .map(|w| match w.state {
                    State::Walking => "walking",
                    State::Arrived => "arrived",
                    State::Stuck => "stuck",
                }))
        });
        f.add_field_method_get("rotation", |_, h| {
            let (y, x, z) = h.pose()?.1.to_euler(glam::EulerRot::YXZ);
            Ok(to_lua(Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI)))
        });
        f.add_field_method_set("rotation", |_, h, v: Vector| {
            let v = from_lua(v)? * (std::f32::consts::PI / 180.0);
            h.place(
                h.pose()?.0,
                glam::Quat::from_euler(glam::EulerRot::YXZ, v.y, v.x, v.z),
                false,
            );
            Ok(())
        });
        f.add_field_method_get("size", |_, h| Ok(to_lua(h.read(Object::scale)?)));
        f.add_field_method_set("size", |_, h, v: Vector| {
            let v = from_lua(v)?.max(Vec3::splat(0.005));
            // Its physical side is made again, which is not worth it for nothing.
            if h.read(|o| o.size)? == v.to_array() {
                return Ok(());
            }
            h.write(|o| o.size = v.to_array())?;
            h.game.borrow_mut().world.remake(h.id);
            Ok(())
        });
        f.add_field_method_get("animation", |_, h| h.read(|o| o.animation.clone()));
        f.add_field_method_set("animation", |_, h, v: Option<String>| {
            if let Some(name) = v.as_deref().filter(|n| *n != "none") {
                h.mover(|m| {
                    m.rig
                        .find(name)
                        .map(drop)
                        .ok_or_else(|| crate::rig::no_such(&m.rig, name))
                })?
                .map_err(lua_error)?;
            }
            h.write(|o| o.animation = v)
        });
        f.add_field_method_get("animations", |_, h| {
            Ok(h.mover(|m| {
                m.rig
                    .clips
                    .iter()
                    .map(|c| c.name.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default())
        });
        f.add_field_method_get("playing", |_, h| {
            h.mover(|m| m.motion.playing(&m.rig).map(str::to_string))
        });
        f.add_field_method_get("fallen", |_, h| Ok(h.game.borrow().world.has_fallen(h.id)));
        f.add_field_method_get("faces", |_, h| h.faces());
        f.add_field_method_get("face", |_, h| {
            let names = h.faces()?;
            h.mover(|m| m.motion.face.and_then(|f| names.get(f as usize).cloned()))
        });
        f.add_field_method_set("face", |_, h, v: Option<String>| {
            let names = h.faces()?;
            let face = v.map(|v| {
                names
                    .iter()
                    .position(|n| n.eq_ignore_ascii_case(&v))
                    .ok_or_else(|| {
                        lua_error(if names.is_empty() {
                            format!("there is no face '{v}', because this model has only one")
                        } else {
                            format!(
                                "there is no face '{v}'. This model has: {}",
                                names.join(", ")
                            )
                        })
                    })
            });
            let face = face.transpose()?.map(|f| f as u8);
            h.mover(|m| m.motion.face = face)
        });
        f.add_field_method_get("visible", |_, h| h.read(|o| o.visible));
        f.add_field_method_set("visible", |_, h, v: bool| h.write(|o| o.visible = v));
        f.add_field_method_get("solid", |_, h| h.read(|o| o.solid));
        f.add_field_method_set("solid", |_, h, v: bool| {
            if h.read(|o| o.solid)? != v {
                h.write(|o| o.solid = v)?;
                h.game.borrow_mut().world.remake(h.id);
            }
            Ok(())
        });
        f.add_field_method_get("tint", |_, h| h.read(|o| o.tint.map(|t| t.to_string())));
        f.add_field_method_set("tint", |_, h, v: Option<String>| {
            let tint = v.map(|t| colour(&t)).transpose()?;
            h.write(|o| o.tint = tint)
        });
        f.add_field_method_get("glow", |_, h| h.read(|o| o.glow));
        f.add_field_method_set("glow", |_, h, v: f32| {
            let v = finite(v)?;
            h.write(|o| o.glow = v)
        });
        f.add_field_method_get("effect", |_, h| h.read(|o| o.effect.clone()));
        f.add_field_method_set("effect", |_, h, v: Option<String>| {
            if let Some(n) = &v {
                h.game
                    .borrow()
                    .world
                    .show
                    .store
                    .find(n)
                    .map_err(lua_error)?;
            }
            h.write(|o| o.effect = v)?;
            h.game
                .borrow_mut()
                .world
                .show_effect(h.id, false)
                .map_err(lua_error)
        });
        f.add_field_method_get("light", |_, h| {
            h.read(|o| o.light.as_ref().map(|l| l.intensity))
        });
        f.add_field_method_set("light", |_, h, v: f32| {
            let v = finite(v)?.max(0.0);
            h.write(|o| o.light.get_or_insert_default().intensity = v)
        });
        f.add_field_method_get("velocity", |_, h| Ok(to_lua(h.body(|b| b.linvel())?)));
        f.add_field_method_set("velocity", |_, h, v: Vector| {
            let v = from_lua(v)?;
            h.body(|b| b.set_linvel(v, true))
        });
        f.add_field_method_get("data", |lua, h| {
            data(lua, &h.shared, h.id as u128, || {
                h.read(|o| o.data.clone()).unwrap_or_default()
            })
        });
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("move_to", |_, h, v: Vector| {
            h.place(from_lua(v)?, h.pose()?.1, true);
            Ok(())
        });
        // In front of the camera: right, up and ahead in metres, turned by pitch, yaw and roll, with this point of it at that place.
        // Instead of the point there can be a list of joints, {{at, turn}, ..}: each is measured from the one before, and the middle of the object sits in the last.
        m.add_method(
            "hold",
            |_, h, (at, turn, point): (Option<Vector>, Option<Vector>, Option<Value>)| {
                let g = &mut *h.game.borrow_mut();
                let Some(i) = g.world.at(h.id) else {
                    return Err(h.gone());
                };
                let Some(at) = at else {
                    g.world.held.remove(&h.id);
                    g.world.changed = true;
                    return Ok(());
                };
                if g.world.scene.objects[i].solid || g.world.things[i].body.is_some() {
                    return Err(lua_error(
                        "only objects with solid=false that aren't loose can be held",
                    ));
                }
                const DEGREES: f32 = std::f32::consts::PI / 180.0;
                let (at, turn) = (
                    from_lua(at)?,
                    turn.map_or(Ok(Vec3::ZERO), from_lua)? * DEGREES,
                );
                // Models look towards +Z, and the camera towards -Z.
                let rot = glam::Quat::from_euler(glam::EulerRot::YXZ, turn.y, turn.x, turn.z)
                    * glam::Quat::from_rotation_y(std::f32::consts::PI);
                let mut pose = (Vec3::new(at.x, at.y, -at.z), rot);
                match point {
                    None | Some(Value::Nil) => {}
                    Some(Value::Vector(p)) => pose.0 -= rot * from_lua(p)?,
                    Some(Value::Table(joints)) => {
                        for j in joints.sequence_values::<Table>() {
                            let j = j?;
                            pose.0 += pose.1 * from_lua(j.get(1)?)?;
                            if let Some(t) = j.get::<Option<Vector>>(2)? {
                                let t = from_lua(t)? * DEGREES;
                                pose.1 *=
                                    glam::Quat::from_euler(glam::EulerRot::YXZ, t.y, t.x, t.z);
                            }
                        }
                    }
                    Some(_) => {
                        return Err(lua_error(
                            "the third must be a place on the object, or a list of joints",
                        ));
                    }
                }
                g.world.held.entry(h.id).or_insert([pose; 2])[1] = pose;
                let v = g.player.view(&g.world, 1.0);
                g.world
                    .set_pose(h.id, v.eye + v.rot * pose.0, v.rot * pose.1, false);
                Ok(())
            },
        );
        // Where a point of the object is in the world. With a second one, the first is measured from there and not from the middle.
        m.add_method("point", |_, h, (at, from): (Vector, Option<Vector>)| {
            let (pos, rot) = h.pose()?;
            Ok(to_lua(
                pos + rot * (from_lua(at)? - from.map_or(Ok(Vec3::ZERO), from_lua)?),
            ))
        });
        m.add_method("push", |_, h, v: Vector| {
            let v = from_lua(v)?;
            h.body(|b| b.apply_impulse(v, true))
        });
        m.add_method("look_at", |_, h, v: Vector| {
            let (pos, _) = h.pose()?;
            let d = (from_lua(v)? - pos).normalize_or(Vec3::NEG_Z);
            let yaw = (-d.x).atan2(-d.z);
            // Characters stay upright, and look towards +Z in their files.
            if h.mover(|_| ()).is_ok() {
                h.place(
                    pos,
                    glam::Quat::from_rotation_y(yaw + std::f32::consts::PI),
                    false,
                );
                return Ok(());
            }
            h.place(
                pos,
                glam::Quat::from_rotation_y(yaw)
                    * glam::Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin()),
                false,
            );
            Ok(())
        });
        m.add_method("animate", |_, h, (name, how): (String, Option<Table>)| {
            let speed = how
                .as_ref()
                .and_then(|t| t.get::<Option<f32>>("speed").transpose())
                .transpose()?
                .unwrap_or(1.0);
            let hold = how
                .as_ref()
                .and_then(|t| t.get::<Option<bool>>("hold").transpose())
                .transpose()?
                .unwrap_or(false);
            let speed = finite(speed)?;
            h.mover(|m| m.motion.play(&m.rig, &name, speed, hold))?
                .map_err(lua_error)
        });
        m.add_method("rest", |_, h, ()| h.mover(|m| m.motion.stop()));
        m.add_method("walk_to", |_, h, (to, how): (Value, Option<Table>)| {
            let to = goal(&to)?;
            let get = |k: &str, usual: f32| {
                how.as_ref().map_or(Ok(usual), |t| {
                    finite(t.get::<Option<f32>>(k)?.unwrap_or(usual))
                })
            };
            let (speed, near) = (
                get("speed", 3.0)?.clamp(0.05, 50.0),
                get(
                    "near",
                    if matches!(to, Goal::Place(_)) {
                        0.3
                    } else {
                        1.2
                    },
                )?
                .clamp(0.1, 1000.0),
            );
            h.read(|_| ())?;
            h.game.borrow_mut().world.walk_to(h.id, to, speed, near);
            Ok(())
        });
        m.add_method("stop_walking", |_, h, ()| {
            h.game.borrow_mut().world.stop_walking(h.id);
            Ok(())
        });
        m.add_method("watch", |_, h, to: Option<Value>| {
            let to = to.filter(|t| !t.is_nil()).map(|t| goal(&t)).transpose()?;
            h.game
                .borrow_mut()
                .world
                .walker(h.id)
                .map(|w| w.watch = to)
                .ok_or_else(|| h.gone())
        });
        m.add_method("shove", |_, h, by: Vector| {
            h.game.borrow_mut().world.shove(h.id, from_lua(by)?);
            Ok(())
        });
        m.add_method("sees", |_, h, (to, how): (Value, Option<Table>)| {
            let to = goal(&to)?;
            let get = |k: &str, usual: f32| {
                how.as_ref().map_or(Ok(usual), |t| {
                    finite(t.get::<Option<f32>>(k)?.unwrap_or(usual))
                })
            };
            let (far, angle) = (get("far", 18.0)?, get("angle", 140.0)?);
            let g = h.game.borrow();
            let Some((feet, tall, except)) = standing(&g, to) else {
                return Ok(false);
            };
            Ok(g.world.sees(h.id, feet, tall, far, angle, except))
        });
        m.add_method(
            "find_cover",
            |lua, h, (from, how): (Value, Option<Table>)| {
                let from = goal(&from)?;
                let far = how
                    .and_then(|t| t.get::<Option<f32>>("far").transpose())
                    .transpose()?
                    .unwrap_or(12.0);
                let far = finite(far)?.clamp(1.0, 60.0);
                let g = &mut *h.game.borrow_mut();
                let Some((feet, ..)) = standing(g, from) else {
                    return Ok(None);
                };
                let Some(c) = g.world.find_cover(h.id, feet, far) else {
                    return Ok(None);
                };
                lua.create_table_from([("hide", to_lua(c.hide)), ("peek", to_lua(c.peek))])
                    .map(Some)
            },
        );
        m.add_method("fall", |_, h, push: Option<Vector>| {
            let push = push
                .map_or(Ok(Vec3::ZERO), from_lua)?
                .clamp_length_max(60.0);
            h.game
                .borrow_mut()
                .world
                .fall(h.id, push)
                .map_err(lua_error)
        });
        m.add_method("get_up", |_, h, ()| {
            let g = &mut *h.game.borrow_mut();
            let takes = g.world.get_up(h.id);
            if takes.is_some() && g.world.scene.player.body == Some(h.id) {
                let (o, tall) = (
                    g.world.object(h.id).map(|o| o.pos()).unwrap_or_default(),
                    g.world.object(h.id).map_or(0.0, |o| o.size[1]),
                );
                let facing = g
                    .world
                    .at(h.id)
                    .map_or(Vec3::NEG_Z, |i| g.world.things[i].new.1 * Vec3::Z);
                g.player.get_up(o - Vec3::Y * tall * 0.5, facing);
            }
            Ok(takes.unwrap_or(0.0))
        });
        m.add_method("destroy", |_, h, ()| {
            h.game.borrow_mut().world.destroy(h.id);
            Ok(())
        });
        m.add_meta_method(MetaMethod::Eq, |_, h, other: Value| {
            Ok(other
                .as_userdata()
                .and_then(|u| u.borrow::<Handle>().ok())
                .is_some_and(|o| o.id == h.id))
        });
        m.add_meta_method(MetaMethod::ToString, |_, h, ()| {
            Ok(h.read(|o| format!("{} (id {})", o.name, o.id))
                .unwrap_or_else(|_| format!("gone (id {})", h.id)))
        });
    }
}

/// A place, an object or the player, as scripts name them.
fn goal(v: &Value) -> mlua::Result<Goal> {
    match v {
        Value::Vector(v) => Ok(Goal::Place(from_lua(*v)?)),
        Value::UserData(u) if u.is::<PlayerHandle>() => Ok(Goal::Player),
        Value::UserData(u) if u.is::<Handle>() => Ok(Goal::Object(u.borrow::<Handle>()?.id)),
        _ => Err(lua_error(
            "this needs a place such as vec(1, 0, 2), an object, or player",
        )),
    }
}

/// Where somebody stands, how tall they are, and the id to leave out when looking at them.
fn standing(g: &Game, who: Goal) -> Option<(Vec3, f32, u32)> {
    match who {
        Goal::Place(p) => Some((p, 1.7, 0)),
        Goal::Object(id) => Some((g.world.feet_of(id)?, g.world.tall(id)?, id)),
        Goal::Player => g
            .player
            .exists()
            .then(|| (g.player.feet(), g.player.settings.height, 0)),
    }
}

struct PlayerHandle(Shares, Rc<Shared>);

/// A visual effect that a script has started.
struct EffectHandle(u32, Shares);

impl EffectHandle {
    /// Nothing happens if it is gone already, as effects end by themselves.
    fn with(&self, f: impl FnOnce(&mut crate::vfx::show::Playing)) {
        if let Some(p) = self.1.borrow_mut().world.show.get(self.0) {
            f(p);
        }
    }
}

impl UserData for EffectHandle {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("playing", |_, e| {
            Ok(e.1.borrow_mut().world.show.get(e.0).is_some())
        });
        f.add_field_method_get("position", |_, e| {
            Ok(e.1
                .borrow_mut()
                .world
                .show
                .get(e.0)
                .map(|p| to_lua(p.position())))
        });
        f.add_field_method_set("position", |_, e, v: Vector| {
            let v = from_lua(v)?;
            e.with(|p| (p.start.on, p.start.at) = (None, v));
            Ok(())
        });
        f.add_field_method_get("size", |_, e| {
            Ok(e.1.borrow_mut().world.show.get(e.0).map(|p| p.start.size))
        });
        f.add_field_method_set("size", |_, e, v: f32| {
            let v = finite(v)?.clamp(0.02, 50.0);
            e.with(|p| p.start.size = v);
            Ok(())
        });
        f.add_field_method_set("to", |_, e, v: Value| {
            let to = effect_goal(&v)?;
            e.with(|p| p.start.goal = to);
            Ok(())
        });
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("stop", |_, e, ()| {
            e.1.borrow_mut().world.show.stop(e.0);
            Ok(())
        });
        m.add_method("move_to", |_, e, v: Vector| {
            let v = from_lua(v)?;
            e.with(|p| p.jump(v));
            Ok(())
        });
    }
}

/// Where an effect ends: a place, an object or the player.
fn effect_goal(v: &Value) -> mlua::Result<Option<crate::vfx::show::Goal>> {
    use crate::vfx::show::Goal;
    Ok(match v {
        Value::Nil => None,
        Value::Vector(v) => Some(Goal::Place(from_lua(*v)?)),
        Value::UserData(u) if u.is::<PlayerHandle>() => {
            Some(Goal::Object(crate::vfx::show::PLAYER))
        }
        Value::UserData(u) => Some(Goal::Object(
            u.borrow::<Handle>()
                .map_err(|_| lua_error("this must be a place, an object or the player"))?
                .id,
        )),
        _ => return Err(lua_error("this must be a place, an object or the player")),
    })
}

/// `effect(name, where, how)`.
fn start_effect(
    game: &Shares,
    (name, place, how): (String, Value, Option<Table>),
) -> mlua::Result<EffectHandle> {
    use crate::vfx::show::{Goal, Start, tinted};
    let mut s = Start::default();
    let at = match effect_goal(&place)? {
        Some(Goal::Place(at)) => at,
        Some(Goal::Object(id)) => {
            s.on = Some(id);
            Vec3::ZERO
        }
        None => {
            return Err(lua_error(
                "effect needs a place, an object or the player after its name",
            ));
        }
    };
    if let Some(h) = &how {
        let get = |k: &str, usual: f32| finite(h.get::<Option<f32>>(k)?.unwrap_or(usual));
        s.size = get("size", 1.0)?.clamp(0.02, 50.0);
        s.speed = get("speed", 1.0)?.clamp(0.05, 10.0);
        s.at = Vec3::Y * get("up", 0.0)?;
        s.goal = effect_goal(&h.get::<Value>("to")?)?;
        s.quiet = h.get::<Option<bool>>("sound")? == Some(false);
        if let Some(c) = h.get::<Option<String>>("color")? {
            s.tint = tinted(colour(&c)?);
        }
        if let Some(t) = h.get::<Option<Vector>>("turn")? {
            let t = from_lua(t)? * (std::f32::consts::PI / 180.0);
            s.rot = glam::Quat::from_euler(glam::EulerRot::YXZ, t.y, t.x, t.z);
        }
        if let Some(d) = h.get::<Option<Vector>>("along")? {
            s.rot =
                glam::Quat::from_rotation_arc(Vec3::Y, from_lua(d)?.normalize_or(Vec3::Y)) * s.rot;
        }
    }
    s.at += at;
    let id = game
        .borrow_mut()
        .world
        .effect(&name, s)
        .map_err(lua_error)?;
    Ok(EffectHandle(id, game.clone()))
}

impl UserData for PlayerHandle {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("exists", |_, p| Ok(p.0.borrow().player.exists()));
        f.add_field_method_get("position", |_, p| Ok(to_lua(p.0.borrow().player.feet())));
        f.add_field_method_set("position", |_, p, v: Vector| {
            p.0.borrow_mut().player.place(from_lua(v)?);
            Ok(())
        });
        f.add_field_method_get("velocity", |_, p| Ok(to_lua(p.0.borrow().player.velocity)));
        f.add_field_method_set("velocity", |_, p, v: Vector| {
            p.0.borrow_mut().player.launch(from_lua(v)?);
            Ok(())
        });
        f.add_field_method_get("yaw", |_, p| Ok(p.0.borrow().player.yaw.to_degrees()));
        f.add_field_method_set("yaw", |_, p, v: f32| {
            let g = &mut p.0.borrow_mut().player;
            g.turn(finite(v)?.to_radians(), g.pitch);
            Ok(())
        });
        f.add_field_method_get("pitch", |_, p| Ok(p.0.borrow().player.pitch.to_degrees()));
        f.add_field_method_set("pitch", |_, p, v: f32| {
            let g = &mut p.0.borrow_mut().player;
            g.turn(g.yaw, finite(v)?.to_radians());
            Ok(())
        });
        // Where the body looks, which only is where the view looks in first person.
        f.add_field_method_get("facing", |_, p| Ok(p.0.borrow().player.facing.to_degrees()));
        f.add_field_method_set("facing", |_, p, v: f32| {
            p.0.borrow_mut().player.face(finite(v)?.to_radians());
            Ok(())
        });
        // The object that shows the player.
        f.add_field_method_get("body", |_, p| {
            let g = p.0.borrow();
            Ok(g.world
                .scene
                .player
                .body
                .filter(|id| g.world.at(*id).is_some())
                .map(|id| Handle {
                    id,
                    game: p.0.clone(),
                    shared: p.1.clone(),
                }))
        });
        f.add_field_method_get("on_ground", |_, p| Ok(p.0.borrow().player.grounded()));
        f.add_field_method_get("enabled", |_, p| Ok(p.0.borrow().player.enabled));
        f.add_field_method_set("enabled", |_, p, v: bool| {
            p.0.borrow_mut().player.enabled = v;
            Ok(())
        });
        f.add_field_method_get("data", |lua, p| data(lua, &p.1, PLAYER, BTreeMap::new));
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("player"));
    }
}

struct CameraHandle(Shares);

impl UserData for CameraHandle {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("position", |_, c| Ok(to_lua(eye(&c.0).0)));
        f.add_field_method_get("direction", |_, c| Ok(to_lua(eye(&c.0).1)));
        f.add_field_method_get("fov", |_, c| Ok(c.0.borrow().player.settings.fov));
        f.add_field_method_set("fov", |_, c, v: f32| {
            c.0.borrow_mut().player.settings.fov = finite(v)?.clamp(10.0, 130.0);
            Ok(())
        });
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_function("shake", |lua, strength: f32| {
            let game = lua
                .app_data_ref::<Shares>()
                .ok_or_else(|| lua_error("internal error"))?;
            let strength = finite(strength)?.clamp(0.0, 3.0);
            let g = &mut *game.borrow_mut();
            g.player.shake(strength);
            // It can be felt too. What a script asks for itself comes first.
            if g.world.rumble.is_none() && strength > 0.0 {
                g.world.rumble = Some([
                    (strength * 0.7).min(1.0),
                    (strength * 0.5).min(1.0),
                    0.12 + 0.2 * strength.min(1.5),
                ]);
            }
            Ok(())
        });
        m.add_function("set", |lua, (a, b): (Vector, Vector)| {
            let to = (from_lua(a)?, from_lua(b)?);
            let game = lua
                .app_data_ref::<Shares>()
                .ok_or_else(|| lua_error("internal error"))?;
            let camera = &mut game.borrow_mut().camera;
            *camera = Some([camera.map_or(to, |c| c[0]), to]);
            Ok(())
        });
        m.add_function("release", |lua, ()| {
            let game = lua
                .app_data_ref::<Shares>()
                .ok_or_else(|| lua_error("internal error"))?;
            game.borrow_mut().camera = None;
            Ok(())
        });
    }
}

/// Where the camera is, and which way it looks.
fn eye(game: &Shares) -> (Vec3, Vec3) {
    let g = game.borrow();
    if let Some([_, (eye, target)]) = g.camera {
        return (eye, (target - eye).normalize_or(Vec3::NEG_Z));
    }
    let v = g.player.view(&g.world, 1.0);
    (v.eye, v.rot * Vec3::NEG_Z)
}

fn colour(text: &str) -> mlua::Result<Rgb> {
    Rgb::parse(text).ok_or_else(|| lua_error(format!("'{text}' is not a colour like #ff8800")))
}

pub fn path(folder: &Path, name: &str) -> Result<PathBuf, String> {
    Ok(folder.join(format!("{}.luau", plain_name(name)?)))
}

/// The text of a script: the project's own, or the one that comes with the engine.
pub fn source(folder: &Path, name: &str) -> Result<String, String> {
    match (
        std::fs::read_to_string(path(folder, name)?),
        crate::ready::find(name),
    ) {
        (Ok(s), _) => Ok(s),
        (_, Some(r)) => Ok(r.source.into()),
        _ => Err(format!("there is no script scripts/{name}.luau")),
    }
}

/// Find mistakes in the writing without running anything.
pub fn check(name: &str, source: &str) -> Result<(), String> {
    let lua = Lua::new();
    lua.load(source)
        .set_name(format!("={name}.luau"))
        .into_function()
        .map(drop)
        .map_err(|e| short(&e))
}

impl Scripts {
    /// Nothing when the scene has no scripts, so that such scenes cost nothing.
    pub fn new(game: &Shares, folder: &Path) -> Option<Self> {
        let (scene, objects): (Vec<String>, Vec<(u32, String)>) = {
            let s = &game.borrow().world.scene;
            (
                s.scripts.clone(),
                s.objects
                    .iter()
                    .filter_map(|o| Some((o.id, o.script.clone()?)))
                    .collect(),
            )
        };
        if scene.is_empty() && objects.is_empty() {
            return None;
        }
        let mut s = Self::empty(game)?;
        s.folder = folder.into();
        for name in scene {
            s.add(&name, None);
        }
        for (id, name) in objects {
            s.add(&name, Some(id));
        }
        for i in 0..s.instances.len() {
            s.start(i);
        }
        s.settle();
        Some(s)
    }

    /// Ready to run code, without any script yet.
    pub fn empty(game: &Shares) -> Option<Self> {
        let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
        let shared: Rc<Shared> = Rc::default();
        match prepare(game, &shared, &deadline) {
            Ok(lua) => Some(Self {
                lua,
                game: game.clone(),
                shared,
                folder: PathBuf::new(),
                instances: vec![],
                files: HashMap::new(),
                deadline,
                roblox: None,
                watched: vec![],
            }),
            Err(e) => {
                game.borrow_mut()
                    .log
                    .add(0.0, format!("scripts could not start: {}", short(&e)));
                None
            }
        }
    }

    /// The stand-in for Roblox with a place in it.
    pub fn roblox(game: &Shares, folder: &Path, stage: crate::roblox::run::Stage) -> Option<Self> {
        let mut s = Self::empty(game)?;
        let root = folder.parent().unwrap_or(folder);
        s.folder = folder.into();
        let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        s.watched = stage
            .report
            .scripts
            .iter()
            .filter_map(|n| crate::roblox::file(root, n).ok())
            .map(|p| {
                let t = when(&p);
                (p, t)
            })
            .collect();
        let started = s.guard(0, || {
            crate::roblox::run::begin(&s.lua, game, &s.deadline, stage.dom)
        });
        match started {
            Ok(h) => s.roblox = Some(h),
            Err(e) => s.problem(None, short(&e)),
        }
        Some(s)
    }
    pub fn finish(&mut self) {
        if let Some(h) = &self.roblox
            && let Err(e) = self.guard(0, || h.finish())
        {
            self.problem(None, short(&e));
        }
    }
    /// What can be pressed in a game for Roblox, or pressing one of them.
    pub fn press_roblox(&mut self, name: Option<&str>) -> Result<serde_json::Value, String> {
        let h = self
            .roblox
            .as_ref()
            .ok_or("this is not a game for Roblox")?;
        let out = match name {
            Some(n) => self.guard(0, || h.press(n)).map(Into::into),
            None => self.guard(0, || h.pressable(&self.lua)),
        };
        out.map_err(|e| short(&e))
    }

    fn problem(&self, i: Option<usize>, text: String) {
        let g = &mut *self.game.borrow_mut();
        let stopped = if i.is_some() {
            " (this script is stopped)"
        } else {
            ""
        };
        g.log.errors += 1;
        g.log.add(
            g.world.time,
            format!("error: {}{stopped}", text.trim_end_matches('.')),
        );
    }

    fn add(&mut self, name: &str, object: Option<u32>) {
        let file = match path(&self.folder, name) {
            Ok(f) => f,
            Err(e) => return self.problem(None, e),
        };
        let source = source(&self.folder, name);
        self.files.insert(
            name.into(),
            std::fs::metadata(&file).and_then(|m| m.modified()).ok(),
        );
        let i = self.instances.len();
        self.instances.push(Instance {
            file: name.into(),
            object,
            update: None,
            touched: None,
            untouched: None,
            saving: None,
            loaded: None,
            shape: None,
            touching: HashSet::new(),
            stopped: source.is_err(),
        });
        let Ok(source) = source else {
            return self.problem(None, format!("there is no script scripts/{name}.luau"));
        };
        let env = match self.environment(object) {
            Ok(e) => e,
            Err(e) => return self.fail(i, &e),
        };
        let chunk = self
            .lua
            .load(source)
            .set_name(format!("={name}.luau"))
            .set_environment(env.clone());
        let ready = self.guard(i, || chunk.exec());
        if let Err(e) = ready {
            return self.fail(i, &e);
        }
        let get = |k: &str| env.raw_get::<Option<Function>>(k).ok().flatten();
        let n = &mut self.instances[i];
        (n.update, n.touched, n.untouched) = (get("update"), get("touched"), get("untouched"));
        (n.saving, n.loaded) = (get("saving"), get("loaded"));
        if (n.touched.is_some() || n.untouched.is_some())
            && let Some(id) = object
        {
            n.shape = self.game.borrow().world.object(id).map(reach);
        }
        // Kept for `start` below, which runs when all scripts are loaded.
        let _ = self.lua.set_named_registry_value(&format!("env{i}"), env);
    }

    /// Every script has its own variables, and sees the shared functions behind them.
    fn environment(&self, object: Option<u32>) -> mlua::Result<Table> {
        let env = self.lua.create_table()?;
        let meta = self.lua.create_table()?;
        meta.set("__index", self.lua.globals())?;
        env.set_metatable(Some(meta))?;
        if let Some(id) = object {
            env.set(
                "self",
                Handle {
                    id,
                    game: self.game.clone(),
                    shared: self.shared.clone(),
                },
            )?;
        }
        Ok(env)
    }

    fn start(&mut self, i: usize) {
        let key = format!("env{i}");
        let env: Option<Table> = self.lua.named_registry_value(&key).ok();
        let _ = self.lua.unset_named_registry_value(&key);
        if let Some(f) = env.and_then(|e| e.raw_get::<Option<Function>>("start").ok().flatten()) {
            self.call(i, &f, ());
        }
    }

    fn guard<R>(&self, i: usize, f: impl FnOnce() -> mlua::Result<R>) -> mlua::Result<R> {
        self.shared.now.set(i);
        self.deadline.set(Some(Instant::now() + TIME_LIMIT));
        let result = f();
        self.deadline.set(None);
        result
    }

    fn call(&mut self, i: usize, f: &Function, args: impl mlua::IntoLuaMulti) {
        if self.instances.get(i).is_none_or(|n| n.stopped) {
            return;
        }
        if let Err(e) = self.guard(i, || f.call::<()>(args)) {
            self.fail(i, &e);
        }
    }

    fn fail(&mut self, i: usize, e: &Error) {
        self.instances[i].stopped = true;
        let mut text = short(e);
        if !text.contains(".luau:") {
            text = format!("{}.luau: {text}", self.instances[i].file);
        }
        self.problem(Some(i), text);
    }

    /// Hand over what came from Discord. It waits for a scene in which a script listens.
    fn discord(&mut self) {
        let listens = |name: &str| self.shared.listeners.borrow().iter().any(|l| l.0 == name);
        let (join, request) = (listens("discord_join"), listens("discord_request"));
        let news = {
            let kept = &mut self.game.borrow_mut().world.discord.news;
            let (now, later) =
                std::mem::take(kept)
                    .into_iter()
                    .partition::<Vec<_>, _>(|n| match n {
                        News::Join(_) => join,
                        News::Request { .. } => request,
                    });
            *kept = later;
            now
        };
        for n in news {
            let message = match n {
                News::Join(code) => self
                    .lua
                    .create_string(code)
                    .map(|s| ("discord_join", Value::String(s))),
                News::Request { id, name } => self
                    .lua
                    .create_table_from([("id", id), ("name", name)])
                    .map(|t| ("discord_request", Value::Table(t))),
            };
            if let Ok((name, value)) = message {
                self.shared.messages.borrow_mut().push((name.into(), value));
            }
        }
    }

    /// Hand over what was pressed in menus.
    fn menus(&mut self) {
        let (messages, errors) = {
            let m = &mut self.game.borrow_mut().world.menus;
            (
                std::mem::take(&mut m.messages),
                std::mem::take(&mut m.errors),
            )
        };
        for (name, value) in messages {
            if let Ok(v) = self.lua.to_value(&value) {
                // Nothing in Luau is nil, also inside of what comes along.
                let v = if value.is_null() { Value::Nil } else { v };
                self.shared.messages.borrow_mut().push((name, v));
            }
        }
        for e in errors {
            self.problem(None, e);
        }
    }

    /// Deliver what was pressed while the game stands still.
    pub fn answer(&mut self) {
        self.menus();
        self.settle();
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(h) = &self.roblox {
            if let Err(e) = self.guard(0, || h.step(&self.game, dt)) {
                self.problem(None, short(&e));
            }
            self.game.borrow_mut().world.bury();
            return;
        }
        self.menus();
        if !self.game.borrow().world.discord.news.is_empty() {
            self.discord();
        }
        let told = std::mem::take(&mut self.game.borrow_mut().world.post.told);
        for (name, value) in told {
            if let Ok(v) = self.lua.to_value(&value) {
                let v = if value.is_null() { Value::Nil } else { v };
                self.shared.messages.borrow_mut().push((name, v));
            }
        }
        for i in 0..self.instances.len() {
            if self.asleep(i) {
                continue;
            }
            if let Some(f) = self.instances[i].update.clone() {
                self.call(i, &f, dt);
            }
        }
        self.timers(dt);
        self.touches();
        {
            let w = &mut self.game.borrow_mut().world;
            w.talk.step(w.time, &mut w.menus);
        }
        self.settle();
    }

    /// Whether what this script belongs to is too far away to matter now.
    fn asleep(&self, i: usize) -> bool {
        let w = &self.game.borrow().world;
        w.scene.load_distance > 0.0
            && self.instances[i]
                .object
                .and_then(|id| w.object(id))
                .is_some_and(|o| o.asleep)
    }

    fn timers(&mut self, dt: f32) {
        let mut due = vec![];
        self.shared.timers.borrow_mut().retain_mut(|t| {
            if !t.alive.get() {
                return false;
            }
            t.left -= dt;
            if t.left > 0.0 {
                return true;
            }
            due.push((t.owner, t.call.clone(), t.alive.clone()));
            if let Some(e) = t.every {
                t.left += e;
            }
            t.every.is_some()
        });
        for (i, f, alive) in due {
            if alive.get() {
                self.call(i, &f, ());
            }
        }
    }

    fn touches(&mut self) {
        for i in 0..self.instances.len() {
            let n = &self.instances[i];
            let (Some(shape), Some(id), false) = (&n.shape, n.object, n.stopped) else {
                continue;
            };
            let now: HashSet<u128> = {
                let g = self.game.borrow();
                let Some(at) = g.world.at(id) else { continue };
                if g.world.is_doomed(id) || g.world.scene.objects[at].asleep {
                    continue;
                }
                g.world
                    .overlaps(shape, g.world.things[at].new, id)
                    .into_iter()
                    .collect()
            };
            if now == n.touching {
                continue;
            }
            let began: Vec<u128> = now.difference(&n.touching).copied().collect();
            let ended: Vec<u128> = n.touching.difference(&now).copied().collect();
            let (touched, untouched) = (n.touched.clone(), n.untouched.clone());
            self.instances[i].touching = now;
            for (who, f) in began
                .iter()
                .map(|w| (w, &touched))
                .chain(ended.iter().map(|w| (w, &untouched)))
            {
                if let Some(f) = f
                    && let Ok(other) = who_is(&self.lua, &self.game, &self.shared, *who)
                {
                    self.call(i, f, other);
                }
            }
        }
    }

    /// Deliver messages, start the scripts of new objects, and remove what was destroyed.
    pub fn settle(&mut self) {
        // A few rounds, because an answer to a message may be another message.
        for _ in 0..8 {
            let messages = std::mem::take(&mut *self.shared.messages.borrow_mut());
            let born = std::mem::take(&mut *self.shared.born.borrow_mut());
            if messages.is_empty() && born.is_empty() {
                break;
            }
            for id in born {
                let script = self
                    .game
                    .borrow()
                    .world
                    .object(id)
                    .and_then(|o| o.script.clone());
                if let Some(name) = script {
                    self.add(&name, Some(id));
                    self.start(self.instances.len() - 1);
                }
            }
            for (name, value) in messages {
                let to: Vec<(Function, usize)> = self
                    .shared
                    .listeners
                    .borrow()
                    .iter()
                    .filter(|l| l.0 == name)
                    .map(|l| (l.1.clone(), l.2))
                    .collect();
                for (f, i) in to {
                    self.call(i, &f, value.clone());
                }
            }
        }
        let gone = self.game.borrow_mut().world.bury();
        if !gone.is_empty() {
            for id in &gone {
                self.shared.data.borrow_mut().remove(&(*id as u128));
            }
            for n in self
                .instances
                .iter_mut()
                .filter(|n| n.object.is_some_and(|o| gone.contains(&o)))
            {
                // Its place in the list stays, because timers refer to it.
                (n.update, n.touched, n.untouched, n.shape, n.stopped) =
                    (None, None, None, None, true);
                (n.saving, n.loaded) = (None, None);
            }
            let stopped = |i: usize| self.instances[i].stopped;
            self.shared.listeners.borrow_mut().retain(|l| !stopped(l.2));
            self.shared
                .timers
                .borrow_mut()
                .retain(|t| !stopped(t.owner));
        }
    }

    /// Run a piece of code in the running game, for testing.
    pub fn run(&mut self, code: &str) -> Result<serde_json::Value, String> {
        if let Some(h) = &self.roblox {
            return self
                .guard(0, || h.run(&self.lua, code))
                .map_err(|e| short(&e));
        }
        let env = self.environment(None).map_err(|e| short(&e))?;
        let i = self.instances.len();
        self.instances.push(Instance {
            file: "run_code".into(),
            object: None,
            update: None,
            touched: None,
            untouched: None,
            saving: None,
            loaded: None,
            shape: None,
            touching: HashSet::new(),
            stopped: false,
        });
        let chunk = self.lua.load(code).set_name("=code").set_environment(env);
        let value = self
            .guard(i, || chunk.eval::<Value>())
            .map_err(|e| short(&e))?;
        self.settle();
        match &value {
            Value::UserData(_) | Value::Function(_) | Value::Thread(_) => {
                Ok(value.to_string().unwrap_or_default().into())
            }
            v => self
                .lua
                .from_value(v.clone())
                .or_else(|_| Ok(v.to_string().unwrap_or_default().into())),
        }
    }

    /// Whether a file has changed since it was read.
    pub fn outdated(&self) -> bool {
        if self
            .watched
            .iter()
            .any(|(p, t)| std::fs::metadata(p).and_then(|m| m.modified()).ok() != *t)
        {
            return true;
        }
        self.files.iter().any(|(name, seen)| {
            path(&self.folder, name)
                .ok()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok())
                != *seen
        })
    }
}

/// The player or an object, as a value for scripts.
fn who_is(lua: &Lua, game: &Shares, shared: &Rc<Shared>, who: u128) -> mlua::Result<Value> {
    match u32::try_from(who) {
        Ok(id) => Ok(Value::UserData(lua.create_userdata(Handle {
            id,
            game: game.clone(),
            shared: shared.clone(),
        })?)),
        Err(_) => lua.globals().get("player"),
    }
}

fn prepare(
    game: &Shares,
    shared: &Rc<Shared>,
    deadline: &Rc<Cell<Option<Instant>>>,
) -> mlua::Result<Lua> {
    let lua = Lua::new();
    lua.set_memory_limit(MEMORY_LIMIT)?;
    lua.set_app_data(game.clone());
    let end = deadline.clone();
    let count = Cell::new(0u32);
    let late: Cell<Option<Instant>> = Cell::new(None);
    lua.set_interrupt(move |lua| {
        // Asking for the time is slow, so only do it now and then. Once it is too late, every
        // further step fails, so that a script can't catch the error and carry on.
        count.set(count.get().wrapping_add(1));
        let Some(limit) = end.get() else {
            return Ok(VmState::Continue);
        };
        if late.get() == Some(limit) || count.get().is_multiple_of(256) && Instant::now() > limit {
            late.set(Some(limit));
            let place = lua.inspect_stack(0, |d| {
                let file = d
                    .source()
                    .short_src
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                format!("{file}:{}: ", d.current_line().unwrap_or(0))
            });
            let ms = TIME_LIMIT.as_millis();
            return Err(lua_error(format!(
                "{}this took longer than {ms} ms in one go. Is there an endless loop?",
                place.unwrap_or_default()
            )));
        }
        Ok(VmState::Continue)
    });
    let g = lua.globals();
    // These could read files or load other code.
    for name in ["require", "loadstring", "load", "dofile", "loadfile"] {
        g.set(name, Value::Nil)?;
    }
    let handle = {
        let (game, shared) = (game.clone(), shared.clone());
        move |id| Handle {
            id,
            game: game.clone(),
            shared: shared.clone(),
        }
    };

    g.set(
        "vec",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(Vector::new(x, y, z)))?,
    )?;
    g.set("player", PlayerHandle(game.clone(), shared.clone()))?;
    g.set("camera", CameraHandle(game.clone()))?;

    let (gm, h) = (game.clone(), handle.clone());
    g.set(
        "find",
        lua.create_function(move |_, name: String| {
            Ok(gm
                .borrow()
                .world
                .scene
                .objects
                .iter()
                .find(|o| o.name == name)
                .map(|o| h(o.id)))
        })?,
    )?;
    let (gm, h) = (game.clone(), handle.clone());
    g.set(
        "find_all",
        lua.create_function(move |_, name: String| {
            Ok(gm
                .borrow()
                .world
                .scene
                .objects
                .iter()
                .filter(|o| o.name.starts_with(&name))
                .map(|o| h(o.id))
                .collect::<Vec<_>>())
        })?,
    )?;
    let (gm, h) = (game.clone(), handle.clone());
    g.set(
        "get",
        lua.create_function(move |_, id: u32| Ok(gm.borrow().world.at(id).map(|_| h(id))))?,
    )?;

    let (gm, h, sh) = (game.clone(), handle.clone(), shared.clone());
    g.set(
        "spawn",
        lua.create_function(move |lua, fields: Table| {
            let fields: serde_json::Value = lua.from_value(Value::Table(fields))?;
            let w = &mut gm.borrow_mut().world;
            let o = patched(&Object::default(), &fields, &w.library).map_err(lua_error)?;
            let scripted = o.script.is_some();
            let id = w.spawn(o).map_err(lua_error)?;
            if scripted {
                sh.born.borrow_mut().push(id);
            }
            Ok(h(id))
        })?,
    )?;

    let (gm, sh) = (game.clone(), shared.clone());
    g.set(
        "raycast",
        lua.create_function(
            move |lua, (from, dir, far): (Vector, Vector, Option<f32>)| {
                let hit = gm.borrow().world.ray(
                    from_lua(from)?,
                    from_lua(dir)?,
                    far.unwrap_or(1000.0),
                    |_| false,
                );
                let Some(hit) = hit else { return Ok(None) };
                let t = lua.create_table()?;
                if !hit.land {
                    t.set(
                        "object",
                        who_is(lua, &gm, &sh, hit.object.map_or(PLAYER, u128::from))?,
                    )?;
                }
                t.set("land", hit.land)?;
                t.set("position", to_lua(hit.position))?;
                t.set("normal", to_lua(hit.normal))?;
                t.set("distance", hit.distance)?;
                Ok(Some(t))
            },
        )?,
    )?;
    let land = lua.create_table()?;
    let gm = game.clone();
    land.set(
        "height",
        lua.create_function(move |_, (x, z): (f32, f32)| {
            Ok(gm
                .borrow()
                .world
                .scene
                .land
                .as_ref()
                .and_then(|l| l.ground(Vec2::new(x, z))))
        })?,
    )?;
    let gm = game.clone();
    land.set(
        "normal",
        lua.create_function(move |_, (x, z): (f32, f32)| {
            Ok(gm
                .borrow()
                .world
                .scene
                .land
                .as_ref()
                .map(|l| to_lua(l.normal(Vec2::new(x, z)))))
        })?,
    )?;
    let gm = game.clone();
    land.set(
        "layer",
        lua.create_function(move |_, (x, z): (f32, f32)| {
            let g = gm.borrow();
            let l = g.world.scene.land.as_ref();
            Ok(l.filter(|l| l.covers(Vec2::new(x, z)))
                .map(|l| l.layers[l.layer_at(Vec2::new(x, z))].name.clone()))
        })?,
    )?;
    let gm = game.clone();
    land.set(
        "change",
        lua.create_function(move |lua, fields: Table| {
            let fields: serde_json::Value = lua.from_value(Value::Table(fields))?;
            crate::land::change(&mut gm.borrow_mut().world.scene, &fields)
                .map(|_| ())
                .map_err(lua_error)
        })?,
    )?;
    g.set("land", land)?;
    let gm = game.clone();
    g.set(
        "find_way",
        lua.create_function(move |lua, (from, to, how): (Value, Value, Option<Table>)| {
            let g = &mut *gm.borrow_mut();
            let get = |k: &str, usual: f32| {
                how.as_ref().map_or(Ok(usual), |t| {
                    finite(t.get::<Option<f32>>(k)?.unwrap_or(usual))
                })
            };
            let room = Room {
                radius: get("radius", 0.3)?.clamp(0.15, 3.0),
                height: get("height", 1.8)?.clamp(0.2, 20.0),
            };
            let (Some((from, ..)), Some((to, ..))) =
                (standing(g, goal(&from)?), standing(g, goal(&to)?))
            else {
                return Ok(None);
            };
            let way = g.world.find_way(room, from, to);
            let t = lua.create_table()?;
            t.set("length", way.length(from))?;
            t.set("whole", way.whole)?;
            t.set(
                "points",
                way.points.into_iter().map(to_lua).collect::<Vec<_>>(),
            )?;
            Ok(Some(t))
        })?,
    )?;
    let gm = game.clone();
    g.set(
        "time",
        lua.create_function(move |_, ()| Ok(gm.borrow().world.time))?,
    )?;
    let gm = game.clone();
    g.set(
        "load_scene",
        lua.create_function(move |_, (name, way): (String, Option<Table>)| {
            plain_name(&name).map_err(lua_error)?;
            let way = way.map(|w| keep::way(&w)).transpose()?.unwrap_or_default();
            gm.borrow_mut().world.next_scene = Some((name, way));
            Ok(())
        })?,
    )?;

    let gm = game.clone();
    g.set(
        "cutscene",
        lua.create_function(move |_, name: Option<String>| {
            let w = &mut gm.borrow_mut().world;
            let Some(name) = name else {
                w.post.ask = Some(None);
                return Ok(0.0);
            };
            let Some(c) = w.scene.cutscenes.iter().find(|c| c.name == name) else {
                let all: Vec<&str> = w.scene.cutscenes.iter().map(|c| c.name.as_str()).collect();
                return Err(lua_error(format!(
                    "there is no cutscene '{name}'. This scene has: {}",
                    if all.is_empty() {
                        "none".into()
                    } else {
                        all.join(", ")
                    }
                )));
            };
            let seconds = c.seconds;
            w.post.ask = Some(Some(name));
            Ok(seconds)
        })?,
    )?;
    let gm = game.clone();
    g.set("sound", lua.create_function(move |_, (name, o): (String, Option<Table>)| {
        let w = &mut gm.borrow_mut().world;
        if crate::sound::info(&name).is_none() && !w.own_sounds.contains(&name) {
            return Err(lua_error(format!("there is no sound '{name}'. The script guide lists the built-in ones, and files go into the sounds folder")));
        }
        let mut s = Sound { name, volume: 1.0, pitch: 1.0, at: None, how: How::Once };
        if let Some(o) = o {
            let get = |k: &str| o.get::<Option<f32>>(k);
            s.volume = finite(get("volume")?.unwrap_or(1.0))?.clamp(0.0, 4.0);
            s.pitch = finite(get("pitch")?.unwrap_or(1.0))?.clamp(0.1, 8.0);
            s.at = o.get::<Option<Vector>>("at")?.map(from_lua).transpose()?;
            if o.get::<Option<bool>>("loop")? == Some(true) {
                s.how = How::Loop;
            }
        }
        w.play(s);
        Ok(())
    })?)?;
    let gm = game.clone();
    g.set("voice", lua.create_function(move |lua, (name, moment, o): (String, String, Option<Table>)| {
        let dice = lua.globals().get::<Table>("math")?.get::<Function>("random")?;
        let dice = [dice.call::<f32>(())?, dice.call::<f32>(())?];
        let (at, always) = o.map_or(Ok((None, false)), |o| mlua::Result::Ok((o.get::<Option<Vector>>("at")?.map(from_lua).transpose()?, o.get::<Option<bool>>("always")? == Some(true))))?;
        let w = &mut gm.borrow_mut().world;
        let Some(said) = w.talk.say(&name, &moment, w.time, dice, always).map_err(lua_error)? else { return Ok(None) };
        if let Some((sound, volume, pitch)) = said.sound {
            if crate::sound::info(&sound).is_none() && !w.own_sounds.contains(&sound) {
                return Err(lua_error(format!("the voice '{name}' needs the sound '{sound}', which is not in the sounds folder")));
            }
            w.play(Sound { name: sound, volume, pitch, at, how: How::Once });
        }
        if !said.words.is_empty() {
            let who = w.talk.who(&name);
            crate::voice::Talk::show(&who, &said.words, &mut w.menus).map_err(lua_error)?;
        }
        Ok(Some(said.words))
    })?)?;
    let gm = game.clone();
    g.set(
        "stop_sound",
        lua.create_function(move |_, name: String| {
            gm.borrow_mut().world.play(Sound {
                name,
                volume: 0.0,
                pitch: 1.0,
                at: None,
                how: How::Stop,
            });
            Ok(())
        })?,
    )?;

    let gm = game.clone();
    g.set("music", lua.create_function(move |_, (name, o): (Option<String>, Option<Table>)| {
        let w = &mut gm.borrow_mut().world;
        let name = name.filter(|n| n != "none").unwrap_or_default();
        if !name.is_empty() && crate::sound::info(&name).is_none() && !w.own_sounds.contains(&name) {
            return Err(lua_error(format!("there is no music '{name}'. Pieces from the studio and files in the sounds folder can be used")));
        }
        let get = |k: &str, usual: f32| o.as_ref().map_or(Ok(usual), |o| finite(o.get::<Option<f32>>(k)?.unwrap_or(usual)));
        let (volume, pitch, fade) = (get("volume", 1.0)?.clamp(0.0, 4.0), get("pitch", 1.0)?.clamp(0.1, 8.0), get("fade", 1.5)?.clamp(0.0, 30.0));
        w.play(Sound { name, volume, pitch, at: None, how: How::Music(fade) });
        Ok(())
    })?)?;

    let input = lua.create_table()?;
    let gm = game.clone();
    input.set(
        "pointer",
        lua.create_function(move |_, ()| {
            let (a, b) = gm.borrow().world.input.pointer;
            Ok((to_lua(a), to_lua(b)))
        })?,
    )?;
    keep::input(&lua, game, &input)?;
    g.set("input", input)?;
    keep::prepare(&lua, game, shared)?;

    let gm = game.clone();
    g.set(
        "effect",
        lua.create_function(move |_, all: (String, Value, Option<Table>)| start_effect(&gm, all))?,
    )?;

    let gm = game.clone();
    g.set(
        "burst",
        lua.create_function(move |_, (at, o): (Vector, Option<Table>)| {
            let get = |k: &str, normal: f32| match &o {
                Some(o) => finite(o.get::<Option<f32>>(k)?.unwrap_or(normal)),
                None => Ok(normal),
            };
            let color = o
                .as_ref()
                .map(|o| o.get::<Option<String>>("color"))
                .transpose()?
                .flatten();
            let color = color.map_or(Ok(Rgb::hex(0xffd24a)), |c| colour(&c))?;
            let (count, speed, size) = (
                get("count", 12.0)?.clamp(0.0, 200.0),
                get("speed", 3.0)?.clamp(0.0, 50.0),
                get("size", 0.07)?.clamp(0.01, 2.0),
            );
            gm.borrow_mut()
                .world
                .burst(from_lua(at)?, count as usize, speed, size, color);
            Ok(())
        })?,
    )?;

    let gm = game.clone();
    g.set(
        "text",
        lua.create_function(
            move |_, (id, words, style): (String, Option<String>, Option<Table>)| {
                let w = &mut gm.borrow_mut().world;
                let Some(text) = words else {
                    w.texts_changed |= w.texts.remove(&id).is_some();
                    return Ok(());
                };
                let old = w.texts.get(&id);
                let mut t = old.cloned().unwrap_or(Text {
                    text: String::new(),
                    x: 0.5,
                    y: 0.1,
                    size: 28.0,
                    color: [240, 236, 228],
                });
                t.text = text.chars().take(2000).collect();
                if let Some(s) = style {
                    let get = |k: &str, old: f32| {
                        s.get::<Option<f32>>(k)
                            .map(|v| v.filter(|v| v.is_finite()).unwrap_or(old))
                    };
                    (t.x, t.y, t.size) = (
                        get("x", t.x)?,
                        get("y", t.y)?,
                        get("size", t.size)?.clamp(4.0, 400.0),
                    );
                    if let Some(c) = s.get::<Option<String>>("color")? {
                        t.color = colour(&c)?.0;
                    }
                }
                if old != Some(&t) {
                    if w.texts.len() >= 500 && old.is_none() {
                        return Err(lua_error("there are already 500 texts on the screen"));
                    }
                    w.texts.insert(id, t);
                    w.texts_changed = true;
                }
                Ok(())
            },
        )?,
    )?;

    let sh = shared.clone();
    let timer = move |lua: &Lua, seconds: f32, every: Option<f32>, call: Function| {
        let alive = Rc::new(Cell::new(true));
        let mut timers = sh.timers.borrow_mut();
        if timers.len() >= 100_000 {
            return Err(lua_error("there are too many timers"));
        }
        timers.push(Timer {
            left: finite(seconds)?,
            every,
            call,
            owner: sh.now.get(),
            alive: alive.clone(),
        });
        lua.create_function(move |_, ()| {
            alive.set(false);
            Ok(())
        })
    };
    let t = timer.clone();
    g.set(
        "after",
        lua.create_function(move |lua, (s, f): (f32, Function)| t(lua, s, None, f))?,
    )?;
    g.set(
        "every",
        lua.create_function(move |lua, (s, f): (f32, Function)| {
            let s = finite(s)?.max(crate::world::STEP);
            timer(lua, s, Some(s), f)
        })?,
    )?;

    let sh = shared.clone();
    g.set(
        "send",
        lua.create_function(move |_, (name, value): (String, Value)| {
            let mut m = sh.messages.borrow_mut();
            if m.len() >= 100_000 {
                return Err(lua_error("too many messages at once"));
            }
            m.push((name, value));
            Ok(())
        })?,
    )?;
    let discord = lua.create_table()?;
    let gm = game.clone();
    discord.set(
        "show",
        lua.create_function(move |lua, v: Value| {
            let shown: Shown = lua.from_value(v)?;
            gm.borrow_mut().world.discord.show(shown).map_err(lua_error)
        })?,
    )?;
    let gm = game.clone();
    discord.set(
        "party",
        lua.create_function(move |lua, v: Option<Table>| {
            let party = v
                .map(|t| lua.from_value::<Party>(Value::Table(t)))
                .transpose()?;
            party
                .as_ref()
                .map_or(Ok(()), Party::check)
                .map_err(lua_error)?;
            gm.borrow_mut().world.discord.party = party;
            Ok(())
        })?,
    )?;
    let gm = game.clone();
    discord.set(
        "answer",
        lua.create_function(move |_, (id, yes): (String, bool)| {
            let answers = &mut gm.borrow_mut().world.discord.answers;
            if answers.len() < 100 && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                answers.push((id, yes));
            }
            Ok(())
        })?,
    )?;
    let gm = game.clone();
    discord.set(
        "connected",
        lua.create_function(move |_, ()| Ok(gm.borrow().world.discord.connected))?,
    )?;
    g.set("discord", discord)?;

    let menu = lua.create_table()?;
    let gm = game.clone();
    menu.set(
        "show",
        lua.create_function(move |lua, (name, values): (String, Option<Table>)| {
            let m = &mut gm.borrow_mut().world.menus;
            for (k, v) in values
                .map(|t| t.pairs::<String, Value>().collect::<mlua::Result<Vec<_>>>())
                .transpose()?
                .unwrap_or_default()
            {
                m.set(&k, plain_value(lua, v)?);
            }
            m.show(&name).map_err(lua_error)
        })?,
    )?;
    let gm = game.clone();
    menu.set(
        "hide",
        lua.create_function(move |_, name: Option<String>| {
            let m = &mut gm.borrow_mut().world.menus;
            match name {
                Some(n) => m.hide(&n),
                None => m.close(),
            }
            Ok(())
        })?,
    )?;
    let gm = game.clone();
    menu.set(
        "badge",
        lua.create_function(move |_, name: String| Ok(gm.borrow().world.menus.has_badge(&name)))?,
    )?;
    let gm = game.clone();
    menu.set(
        "showing",
        lua.create_function(move |_, name: Option<String>| {
            let m = &gm.borrow().world.menus;
            Ok(name.map_or(m.has_menu(), |n| m.is_open(&n)))
        })?,
    )?;
    let gm = game.clone();
    menu.set(
        "set",
        lua.create_function(move |lua, (name, v): (Value, Value)| {
            let m = &mut gm.borrow_mut().world.menus;
            match name {
                Value::Table(t) => {
                    for p in t.pairs::<String, Value>() {
                        let (k, v) = p?;
                        m.set(&k, plain_value(lua, v)?);
                    }
                }
                n => m.set(&n.to_string()?, plain_value(lua, v)?),
            }
            Ok(())
        })?,
    )?;
    let gm = game.clone();
    menu.set(
        "get",
        lua.create_function(move |lua, name: String| {
            let v = gm.borrow().world.menus.get(&name);
            v.filter(|v| !v.is_null())
                .map_or(Ok(Value::Nil), |v| lua.to_value(&v))
        })?,
    )?;
    let gm = game.clone();
    menu.set(
        "change",
        lua.create_function(move |lua, (screen, id, set): (String, String, Table)| {
            let set = lua.from_value::<serde_json::Value>(Value::Table(set))?;
            gm.borrow_mut()
                .world
                .menus
                .change(&screen, &id, &set)
                .map_err(lua_error)
        })?,
    )?;
    g.set("menu", menu)?;

    let sh = shared.clone();
    g.set(
        "on",
        lua.create_function(move |_, (name, f): (String, Function)| {
            sh.listeners.borrow_mut().push((name, f, sh.now.get()));
            Ok(())
        })?,
    )?;

    let gm = game.clone();
    g.set(
        "print",
        lua.create_function(move |_, words: Variadic<Value>| {
            let line = words
                .iter()
                .map(|w| w.to_string())
                .collect::<mlua::Result<Vec<_>>>()?
                .join(" ");
            let game = &mut *gm.borrow_mut();
            game.log.add(game.world.time, line);
            Ok(())
        })?,
    )?;
    // From here on nothing shared can be replaced, and each script writes only to its own variables.
    lua.sandbox(true)?;
    Ok(lua)
}

/// What a script gives a menu: numbers, words, yes or no, and tables of them.
fn plain_value(lua: &Lua, v: Value) -> mlua::Result<serde_json::Value> {
    match v {
        Value::Nil => Ok(serde_json::Value::Null),
        v => lua.from_value(v),
    }
}

#[cfg(test)]
mod tests {
    use crate::play::Play;
    use crate::player::Input;
    use crate::scene::{Object, Scene, Shape};
    use crate::world::STEP;
    use glam::{Vec2, Vec3};
    use std::path::PathBuf;
    use std::rc::Rc;

    struct Try {
        folder: PathBuf,
        play: Play,
    }
    impl Drop for Try {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
    impl Try {
        /// A floor, and the given objects and scripts. The script called "rules" runs for the scene.
        fn new(name: &str, objects: Vec<Object>, scripts: &[(&str, &str)]) -> Self {
            let folder = std::env::temp_dir()
                .join(format!("railshot-scripts-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            for (n, text) in scripts {
                std::fs::write(folder.join(format!("{n}.luau")), text).unwrap();
            }
            let mut scene = Scene::default();
            scene.add(Object {
                name: "Floor".into(),
                position: [0.0, -0.5, 0.0],
                size: [40.0, 1.0, 40.0],
                ..Default::default()
            });
            for o in objects {
                scene.add(o);
            }
            if scripts.iter().any(|s| s.0 == "rules") {
                scene.scripts.push("rules".into());
            }
            Self {
                play: Play::new(&scene, Rc::default(), &folder),
                folder,
            }
        }
        fn run(&mut self, seconds: f32, input: Input) {
            for _ in 0..(seconds / STEP) as usize {
                self.play.update(STEP * 1.0001, input);
            }
        }
        fn log(&self) -> String {
            self.play
                .game()
                .log
                .lines
                .iter()
                .map(|l| l.1.clone())
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
    fn with(name: &str, script: &str, o: Object) -> Object {
        Object {
            name: name.into(),
            script: Some(script.into()),
            ..o
        }
    }

    /// A model that stands, walks and runs, as the player and as somebody whom a script moves.
    #[test]
    fn characters_move_by_themselves_and_as_told() {
        let mut library = crate::assets::Library::default();
        library
            .models
            .push(("pole".into(), crate::rig::tests::model()));
        let who = |name: &str| Object {
            name: name.into(),
            shape: Shape::Model,
            model: Some("pole".into()),
            size: [0.5, 2.0, 0.5],
            solid: false,
            ..Default::default()
        };
        let mut scene = Scene::default();
        scene.add(Object {
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        let hero = scene.add(who("Hero"));
        scene.add(Object {
            position: [5.0, 1.0, 5.0],
            ..who("Guard")
        });
        scene.player.body = Some(hero);
        scene.player.kind = crate::scene::PlayerKind::ThirdPerson;
        let mut play = Play::new(&scene, Rc::new(library), &PathBuf::from("no-scripts"));
        let go = |p: &mut Play, seconds: f32, input: Input| {
            (0..(seconds / STEP) as usize).for_each(|_| p.update(STEP * 1.0001, input))
        };
        let playing = |p: &mut Play, name: &str| {
            p.run(&format!("return find('{name}').playing"))
                .unwrap()
                .to_string()
        };
        go(&mut play, 1.0, Input::default());
        assert!(
            playing(&mut play, "Hero").contains("Idle")
                && playing(&mut play, "Guard").contains("Idle")
        );
        assert!(play.take_moved(), "breathing has to be drawn");
        go(
            &mut play,
            1.0,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        let hero_plays = playing(&mut play, "Hero");
        assert!(
            hero_plays.contains("Walk") || hero_plays.contains("Run"),
            "{hero_plays}"
        );
        assert!(playing(&mut play, "Guard").contains("Idle"));
        play.draw(|_, _, figures, _| {
            assert!(figures.len() == 2 && figures.values().all(|f| f.0.len() == 2))
        });

        play.run(
            "every(1/120, function() local g = find('Guard') g.position += vec(0, 0, 2/120) end)",
        )
        .unwrap();
        go(&mut play, 1.0, Input::default());
        assert!(
            playing(&mut play, "Guard").contains("Walk"),
            "{}",
            playing(&mut play, "Guard")
        );
        let told = play.run("local g = find('Guard') return table.concat({tostring(g:animate('attack')), #g.animations, g.playing, tostring((pcall(function() g:animate('Dance') end)))}, ' ')").unwrap().to_string();
        assert!(
            told.contains("0.5")
                && told.contains('4')
                && told.contains("Attack")
                && told.contains("false"),
            "{told}"
        );
        go(&mut play, 1.0, Input::default());
        assert!(
            playing(&mut play, "Guard").contains("Walk"),
            "the attack is over"
        );
        play.run("find('Guard').animation = 'Attack'").unwrap();
        go(&mut play, 1.0, Input::default());
        assert!(
            playing(&mut play, "Guard").contains("Attack"),
            "again and again"
        );
        // It looks along +Z, so turning towards something in that direction is no turn.
        let turn = play
            .run("local g = find('Guard') g:look_at(g.position + vec(0, 3, 9)) return g.rotation.y")
            .unwrap();
        assert!(
            turn.to_string()
                .trim_matches('"')
                .parse::<f32>()
                .is_ok_and(|v| v.abs() < 0.01 || (v.abs() - 360.0).abs() < 0.01),
            "{turn}"
        );
    }

    /// Somebody made of bones, as the player and as somebody who is run over.
    #[test]
    fn players_and_others_fall_and_get_up() {
        let mut library = crate::assets::Library::default();
        let model = crate::character::Character::default().make().unwrap();
        let size = model.size.to_array();
        library.models.push(("someone".into(), model));
        let who = |name: &str, x: f32| Object {
            name: name.into(),
            shape: Shape::Model,
            model: Some("someone".into()),
            size,
            position: [x, size[1] * 0.5, 0.0],
            ..Default::default()
        };
        let mut scene = Scene::default();
        scene.add(Object {
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        let hero = scene.add(Object {
            solid: false,
            ..who("Hero", 0.0)
        });
        scene.add(Object {
            script: Some("topple".into()),
            ..who("Guard", 6.0)
        });
        scene.add(Object {
            name: "Ball".into(),
            shape: Shape::Sphere,
            position: [8.5, 1.0, 0.0],
            size: [0.5; 3],
            dynamic: true,
            ..Default::default()
        });
        scene.player.body = Some(hero);
        scene.player.kind = crate::scene::PlayerKind::ThirdPerson;
        let mut play = Play::new(&scene, Rc::new(library), &PathBuf::from("no-scripts"));
        let go = |p: &mut Play, seconds: f32| {
            (0..(seconds / STEP) as usize).for_each(|_| p.update(STEP * 1.0001, Input::default()))
        };
        let told = |p: &mut Play, code: &str| p.run(code).unwrap();
        go(&mut play, 0.5);
        told(
            &mut play,
            "find('Ball').velocity = vec(-9, 0, 0) find('Hero'):fall(vec(0, 1, 5))",
        );
        go(&mut play, 1.5);
        assert_eq!(
            told(
                &mut play,
                "return find('Guard').fallen and find('Hero').fallen"
            ),
            true
        );
        // The player lies where the body does, and so does the camera.
        let (player, body) = (
            play.game().player.feet(),
            play.game().world.object(hero).unwrap().pos(),
        );
        assert!(
            body.z > 0.3 && body.y < 0.6 && (player - body).with_y(0.0).length() < 0.1,
            "{player} {body}"
        );
        let eye = play.view().eye;
        assert!(
            told(&mut play, "return find('Hero'):get_up()")
                .as_f64()
                .unwrap()
                > 0.5
        );
        go(&mut play, 0.05);
        assert!(
            play.view().eye.distance(eye) < 0.4,
            "the camera doesn't jump"
        );
        go(&mut play, 2.5);
        assert_eq!(
            told(
                &mut play,
                "return find('Guard').fallen or find('Hero').fallen"
            ),
            false
        );
        assert!(play.game().player.grounded() && play.game().player.feet().y.abs() < 0.1);
        let wrong = play.run("find('Ball'):fall()").unwrap_err();
        assert!(wrong.contains("can't fall"), "{wrong}");
        assert_eq!(play.game().log.errors, 0, "{:?}", play.game().log.lines);
    }

    /// A cutscene that starts by itself, tells the scripts of it, and can be skipped or played again.
    #[test]
    fn cutscenes_play_tell_and_are_skipped() {
        let mut library = crate::assets::Library::default();
        let model = crate::character::Character::default().make().unwrap();
        let size = model.size.to_array();
        library.models.push(("someone".into(), model));
        let mut scene = Scene::default();
        scene.add(Object {
            position: [0.0, -0.5, 0.0],
            size: [80.0, 1.0, 80.0],
            ..Default::default()
        });
        let hero = scene.add(Object {
            name: "Hero".into(),
            shape: Shape::Model,
            model: Some("someone".into()),
            size,
            position: [0.0, size[1] * 0.5, 0.0],
            solid: false,
            ..Default::default()
        });
        let ghost = scene.add(Object {
            name: "Ghost".into(),
            position: [3.0, 1.0, 0.0],
            ..Default::default()
        });
        scene.player.body = Some(hero);
        scene.player.kind = crate::scene::PlayerKind::ThirdPerson;
        let y = size[1] * 0.5;
        let cut = serde_json::json!({"name": "intro", "seconds": 3, "start": true, "fade_out": 0.5, "camera": [{"at": 0, "eye": [0, 2, 9], "look": hero}],
            "actors": [{"object": hero, "path": [{"at": 0, "position": [0, y, 0]}, {"at": 2, "position": [4, y, 0]}]}, {"object": ghost, "only_here": true}],
            "sounds": [{"at": 0, "name": "confirm"}], "events": [{"at": 1, "send": "half", "value": {"n": 7}}, {"at": 2.5, "send": "late"}]});
        scene.cutscenes.push(serde_json::from_value(cut).unwrap());
        let mut play = Play::new(&scene, Rc::new(library), &PathBuf::from("no-scripts"));
        let go = |p: &mut Play, seconds: f32, input: Input| {
            (0..(seconds / STEP) as usize).for_each(|_| p.update(STEP * 1.0001, input))
        };
        assert!(
            (play.view().eye - Vec3::new(0.0, 2.0, 9.0)).length() < 0.01,
            "from the first picture on"
        );
        play.run("log = {} for _, n in {'cutscene_start', 'cutscene_end', 'half', 'late'} do on(n, function(v) print(n, type(v) == 'table' and v.n or v) end) end").unwrap();
        let visible = |p: &Play| p.game().world.object(ghost).unwrap().visible;
        // Keys do nothing meanwhile.
        go(
            &mut play,
            1.5,
            Input {
                walk: Vec2::Y,
                jump: true,
                ..Default::default()
            },
        );
        let at = play.game().world.object(hero).unwrap().pos();
        assert!(
            at.x > 1.5 && at.z.abs() < 0.01 && visible(&play) && play.overlay().bars > 0.9,
            "{at}"
        );
        assert!(play.game().world.heard.iter().any(|h| h.1 == "confirm"));
        // A game saved in the middle goes on there.
        let saved = play.snapshot(&scene);
        let library = play.game().world.library.clone();
        let again = |s: &crate::save::Snapshot| {
            let mut p = Play::new(&scene, library.clone(), &PathBuf::from("no-scripts"));
            p.restore(s, &scene, None);
            p
        };
        let back = again(&saved);
        let (now, then) = (
            back.game().cutscene.as_ref().unwrap().time,
            play.game().cutscene.as_ref().unwrap().time,
        );
        assert!(
            (now - then).abs() < 0.02
                && back.game().world.object(hero).unwrap().pos().distance(at) < 0.05
        );
        play.game_mut().world.input.press("space", true);
        go(&mut play, 0.1, Input::default());
        let log = play
            .game()
            .log
            .lines
            .iter()
            .map(|l| l.1.clone())
            .collect::<Vec<_>>()
            .join("|");
        for part in [
            "cutscene_start intro",
            "half 7",
            "late",
            "cutscene_end intro",
        ] {
            assert!(log.replace('\t', " ").contains(part), "{part}: {log}");
        }
        assert!(
            log.find("late") < log.find("cutscene_end")
                && play.game().cutscene.is_none()
                && !visible(&play)
        );
        // The player goes on from where the cutscene would have left them.
        let feet = play.game().player.feet();
        assert!((feet - Vec3::new(4.0, 0.0, 0.0)).length() < 0.15, "{feet}");
        go(
            &mut play,
            1.0,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        assert!(play.game().player.feet().distance(feet) > 2.0);
        // Saved after it, it isn't seen again, and who has fallen still lies there.
        play.game_mut().world.fall(hero, Vec3::ZERO).unwrap();
        go(&mut play, 0.5, Input::default());
        let saved = play.snapshot(&scene);
        let here = play.game().world.object(hero).unwrap().pos();
        let mut back = again(&saved);
        go(&mut back, 0.5, Input::default());
        assert!(
            back.game().cutscene.is_none() && !visible(&back) && back.game().world.has_fallen(hero)
        );
        let there = back.game().world.object(hero).unwrap().pos();
        assert!((there - here).with_y(0.0).length() < 0.8, "{here} {there}");
        play.game_mut().world.get_up(hero).unwrap();
        go(&mut play, 0.1, Input::default());
        let eye = play.view().eye;
        assert_eq!(play.run("return cutscene('intro')").unwrap(), 3.0);
        go(&mut play, 0.1, Input::default());
        assert!(play.game().cutscene.is_some() && play.view().eye.distance(eye) > 1.0);
        play.run("cutscene()").unwrap();
        go(&mut play, 0.1, Input::default());
        assert!(play.game().cutscene.is_none());
        assert!(play.run("cutscene('outro')").unwrap_err().contains("intro"));
        assert_eq!(play.game().log.errors, 0);
    }

    #[test]
    fn discord_hands_over_invites_once_a_script_listens() {
        let mut t = Try::new("discord", vec![], &[("rules", "
            discord.show{details='Level 3', state='Exploring'}
            discord.party{id='room', size=1, max=4, code='abc'}
            on('discord_join', function(code) print('join ' .. code) end)
            after(0.5, function() on('discord_request', function(who) print(who.name) discord.answer(who.id, true) end) end)
            print(pcall(discord.party, {id='x', size=5, max=4}))")]);
        t.play.game_mut().world.discord.news = vec![
            super::News::Request {
                id: "42".into(),
                name: "sam".into(),
            },
            super::News::Join("their-game".into()),
        ];
        t.run(1.0, Input::default());
        let log = t.log();
        assert!(
            log.contains("false") && log.contains("max that isn't smaller"),
            "{log}"
        );
        assert!(
            log.find("join their-game").unwrap() < log.find("sam").unwrap(),
            "{log}"
        );
        let g = t.play.game();
        let d = &g.world.discord;
        assert_eq!(
            (d.shown.details.as_str(), d.party.as_ref().map(|p| p.max)),
            ("Level 3", Some(4))
        );
        assert_eq!(d.answers, [("42".to_string(), true)]);
    }

    #[test]
    fn a_menu_stops_the_game_and_its_buttons_reach_scripts() {
        let mut t = Try::new("menus", vec![], &[("rules", "
            local ticks = 0
            menu.show('shop', { coins = 5, goods = { { name = 'Rope', price = 3 }, { name = 'Lamp', price = 9 } } })
            on('press', function(p) print(p.screen, p.id, p.index) end)
            on('buy', function(item) menu.set('coins', menu.get('coins') - item.price) print('bought ' .. item.name) end)
            function update() ticks += 1 menu.set('ticks', ticks) end")]);
        t.play.game_mut().world.menus.show_this("shop", serde_json::from_value(serde_json::json!({ "menu": true, "pauses": true, "seconds": 0, "elements": [
            { "id": "list", "flow": "column", "each": "goods" },
            { "id": "buy", "kind": "button", "in": "list", "text": "{name}", "needs": "coins >= price", "do": ["send buy"] },
            { "id": "done", "kind": "button", "y": 500, "text": "Done", "do": ["close"] }
        ] })).unwrap());
        t.run(
            0.5,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        let feet = t.play.game().player.feet();
        {
            let m = &mut t.play.game_mut().world.menus;
            assert!(m.pauses() && m.get("ticks").is_none());
            m.press("buy#1", None).unwrap();
            assert!(m.press("buy#2", None).is_err(), "it costs too much");
        }
        t.run(0.1, Input::default());
        assert_eq!(t.log(), "shop buy 1\nbought Rope");
        assert_eq!(
            t.play.game().world.menus.get("coins").unwrap().as_f64(),
            Some(2.0)
        );
        t.play.game_mut().world.menus.press("done", None).unwrap();
        t.run(
            0.5,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        assert!(
            t.play.game().player.feet().distance(feet) > 0.5
                && t.play.game().world.menus.get("ticks").is_some()
        );
    }

    #[test]
    fn a_coin_is_picked_up_and_counted() {
        let coin = |z: f32| {
            with(
                "Coin",
                "coin",
                Object {
                    position: [0.0, 1.0, z],
                    size: [0.4; 3],
                    solid: false,
                    ..Default::default()
                },
            )
        };
        let mut t = Try::new(
            "coin",
            vec![coin(-2.0), coin(-4.0)],
            &[
                (
                    "coin",
                    "function update(dt) self.rotation += vec(0, 90 * dt, 0) end\nfunction touched(other) if other == player then send('coin', 1) self:destroy() end end",
                ),
                (
                    "rules",
                    "local n = 0\non('coin', function(v) n += v text('score', 'Coins: ' .. n) end)",
                ),
            ],
        );
        t.run(
            1.6,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        assert_eq!(t.log(), "");
        let g = t.play.game();
        assert_eq!(g.world.texts["score"].text, "Coins: 2");
        assert!(!g.world.scene.objects.iter().any(|o| o.name == "Coin"));
    }

    #[test]
    fn a_lift_carries_the_player_and_a_wall_is_no_longer_there_after_destroy() {
        let lift = with(
            "Lift",
            "lift",
            Object {
                position: [0.0, 0.05, 0.0],
                size: [3.0, 0.1, 3.0],
                ..Default::default()
            },
        );
        let wall = Object {
            name: "Wall".into(),
            position: [0.0, 1.0, -3.0],
            size: [6.0, 8.0, 0.2],
            ..Default::default()
        };
        let mut t = Try::new(
            "lift",
            vec![lift, wall],
            &[(
                "lift",
                "function update(dt)\n if time() < 2 then self.position += vec(1, 1, 0) * dt end\nend\nafter(1, function() find('Wall'):destroy() end)",
            )],
        );
        t.run(2.5, Input::default());
        assert_eq!(t.log(), "");
        let feet = t.play.game().player.feet();
        assert!(
            (feet.y - 2.1).abs() < 0.12 && (feet.x - 2.0).abs() < 0.12,
            "the lift left the player at {feet}"
        );
        t.run(
            1.5,
            Input {
                walk: Vec2::Y,
                ..Default::default()
            },
        );
        assert!(
            t.play.game().player.feet().z < -4.0,
            "the wall is still in the way"
        );
    }

    #[test]
    fn mistakes_are_reported_with_their_line_and_stop_only_that_script() {
        let mut t = Try::new(
            "errors",
            vec![
                with("A", "broken", Object::default()),
                with("B", "endless", Object::default()),
                with("C", "wrong", Object::default()),
                with("D", "missing", Object::default()),
                with("E", "good", Object::default()),
                with("F", "catches", Object::default()),
            ],
            &[
                ("broken", "local x = = 1"),
                ("endless", "function update()\n while true do end\nend"),
                (
                    "catches",
                    "while true do pcall(function() while true do end end) end",
                ),
                ("wrong", "function update()\n local a\n a.b = 1\nend"),
                (
                    "good",
                    "local n = 0\nfunction update() n += 1 if n == 60 then print('still here') end end",
                ),
            ],
        );
        t.run(1.0, Input::default());
        let log = t.log();
        for part in [
            "broken.luau:1:",
            "endless.luau:2:",
            "endless loop?",
            "catches.luau",
            "wrong.luau:3:",
            "scripts/missing.luau",
            "still here",
        ] {
            assert!(log.contains(part), "'{part}' is not in the log:\n{log}");
        }
        assert_eq!(t.play.game().log.errors, 5, "{log}");
    }

    #[test]
    fn scripts_have_no_way_out() {
        let t = Try::new(
            "sandbox",
            vec![],
            &[(
                "rules",
                "print(io, os and os.execute, require, loadfile, dofile, package, debug and debug.getregistry)\n\
             print(pcall(function() math.floor = 1 end))\nprint((pcall(function() getmetatable('').__index = nil end)))",
            )],
        );
        let log = t.log();
        assert!(
            log.lines().next().unwrap().split(' ').all(|w| w == "nil"),
            "{log}"
        );
        assert!(
            log.lines().nth(1).unwrap().starts_with("false") && log.lines().nth(2) == Some("false"),
            "{log}"
        );
    }

    #[test]
    fn scripts_start_move_and_stop_effects() {
        let mut t = Try::new(
            "effects",
            vec![Object {
                name: "Post".into(),
                size: [0.2, 1.0, 0.2],
                position: [0.0, 0.5, -3.0],
                ..Default::default()
            }],
            &[(
                "rules",
                "\
            function start()\n\
              flame = effect('campfire', vec(2, 0, 0))\n\
              effect('small-blast', vec(-4, 0, 0), {size=2, quiet=true})\n\
              find('Post').effect = 'torch'\n\
              print(pcall(effect, 'no-such-thing', vec(0, 0, 0)))\n\
            end\n\
            function update() if time() > 1 and flame then flame:stop() flame = nil find('Post').effect = nil end end",
            )],
        );
        t.run(0.5, Input::default());
        assert_eq!(t.play.game().world.show.playing.len(), 3, "{}", t.log());
        assert!(
            t.log().starts_with("false") && t.log().contains("no-such-thing"),
            "{}",
            t.log()
        );
        // Flames and smoke burn out by themselves, and then nothing is left to draw.
        t.run(7.0, Input::default());
        assert!(t.play.game().world.show.playing.is_empty(), "{}", t.log());
    }

    #[test]
    fn things_can_be_made_pushed_hit_and_controlled() {
        let mut t = Try::new(
            "make",
            vec![],
            &[(
                "rules",
                "\
            function start()\n\
              local b = spawn{name='Ball', shape='sphere', position=vec(5, 0.5, 0), dynamic=true}\n\
              b:push(vec(0, 0, -400))\n\
              b.data.points = 7\n\
              local hit = raycast(vec(0, 5, 3), vec(0, -1, 0))\n\
              print(hit.object.name, hit.distance)\n\
              camera.set(vec(0, 9, 9), vec(0, 0, 0))\n\
            end\n\
            function update() if input.pressed('e') then print('e', find('Ball').data.points) end end",
            )],
        );
        t.run(0.5, Input::default());
        t.play.game_mut().world.input.press("e", true);
        t.run(0.5, Input::default());
        assert_eq!(t.log(), "Floor 5\ne 7");
        let g = t.play.game();
        let ball = g
            .world
            .scene
            .objects
            .iter()
            .find(|o| o.name == "Ball")
            .unwrap();
        assert!(
            ball.position[2] < -0.5 && ball.shape == Shape::Sphere,
            "the ball is at {:?}",
            ball.position
        );
        drop(g);
        assert!(t.play.view().eye.distance(Vec3::new(0.0, 9.0, 9.0)) < 0.01);
    }
}

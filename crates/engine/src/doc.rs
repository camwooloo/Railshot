//! The open scene, with undo and everything the editor and AI tools may do to it.

use crate::starters::Starter;
use crate::assets::{Library, Reading, Style, plain_name};
use crate::look;
use crate::mesh::DRAWN;
use crate::render::{DrawItem, LightItem};
use crate::rig::{Face, Figure};
use crate::scene::{Environment, LightKind, Material, Object, PlayerSettings, Scene, Shape, check_object, default_room};
use glam::{Quat, Vec2, Vec3};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const UNDO_LEVELS: usize = 200;
/// Bytes of earlier shapes of the land that are kept for undoing.
const LAND_KEPT: usize = 700 << 20;
pub const START_SCENE: &str = "first-room";

pub struct Doc {
    pub root: PathBuf,
    /// Name of the scene file, without folder or ending.
    pub file: String,
    pub scene: Scene,
    pub library: Rc<Library>,
    pub style: Style,
    pub selected: Option<u32>,
    pub discord: crate::discord::Settings,
    /// Graphics options of this project, where they differ from the quality level.
    pub detail: crate::detail::Detail,
    /// The piece of music or the sound effect that is open in the studio.
    pub desk: crate::studio::desk::Desk,
    /// NVIDIA's SimReady assets on their way here.
    pub simready: crate::simready::Shop,
    /// The project's visual effects.
    pub effects: crate::vfx::Store,
    /// Skins of weapons, charms that hang on them, and voices.
    pub skins: crate::kept::Store<crate::arms::skin::Skin>,
    pub charms: crate::kept::Store<crate::arms::charm::Charm>,
    pub voices: crate::kept::Store<crate::voice::Voice>,
    /// The revisions of skins and charms that the models were made of.
    gear: (u64, u64),
    /// The menu or display that is open in the designer.
    pub menu_desk: crate::menu::desk::Desk,
    /// The badge that is open there.
    pub badge_desk: crate::menu::desk::Desk<crate::menu::badge::Badge>,
    /// Goes up with every change, so that others know when to update.
    pub revision: u64,
    /// Goes up when models or style colours change.
    pub assets_revision: u64,
    /// Goes up whenever a motion of the project or who has it changes.
    pub motions_revision: u64,
    saved: Scene,
    /// The revision that `unsaved` last looked at, and what it found.
    differs: std::cell::Cell<(u64, bool)>,
    /// The same for whether anything in the scene has an effect.
    has_effects: std::cell::Cell<(u64, bool)>,
    /// What the file of the open scene held when it was last read or written here. None for a scene that has no file yet.
    on_disk: Option<Vec<u8>>,
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    before: Option<Scene>,
}

impl Doc {
    pub fn open(root: &Path, file: Option<&str>) -> Result<Self, String> {
        let mut doc = Self::shelf(root);
        doc.style = match std::fs::read_to_string(root.join("style.json")) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("style.json: {e}"))?,
            Err(_) => Style::default(),
        };
        let name = file.unwrap_or(START_SCENE);
        if file.is_none() && !doc.scene_path(name)?.exists() {
            doc.scene = default_room();
            doc.save(Some(name))?;
        } else {
            for warning in doc.load(name)? {
                eprintln!("{warning}");
            }
        }
        Ok(doc)
    }

    /// What a project has in its folders, without opening a scene of it. Nothing is written.
    pub fn shelf(root: &Path) -> Self {
        let discord = crate::discord::Settings::load(root).unwrap_or_else(|e| {
            eprintln!("{e}");
            Default::default()
        });
        let detail = crate::detail::Detail::load(root).unwrap_or_else(|e| {
            eprintln!("{e}");
            Default::default()
        });
        Self {
            discord,
            detail,
            simready: Default::default(),
            motions_revision: 0,
            desk: crate::studio::desk::Desk::new(root.join("sounds")),
            effects: crate::vfx::Store::open(crate::vfx::folder(root)),
            skins: crate::kept::Store::open(root),
            charms: crate::kept::Store::open(root),
            voices: crate::kept::Store::open(root),
            gear: (0, 0),
            menu_desk: crate::menu::desk::Desk::new(root.join("menus")),
            badge_desk: crate::menu::desk::Desk::new(root.join("badges")),
            root: root.into(),
            file: String::new(),
            scene: Scene::default(),
            saved: Scene::default(),
            differs: std::cell::Cell::new((u64::MAX, false)),
            has_effects: std::cell::Cell::new((u64::MAX, false)),
            on_disk: None,
            library: Rc::default(),
            style: Style::default(),
            selected: None,
            revision: 1,
            assets_revision: 1,
            undo: vec![],
            redo: vec![],
            before: None,
        }
    }

    fn scene_path(&self, name: &str) -> Result<PathBuf, String> {
        Ok(self.root.join("scenes").join(format!("{}.json", plain_name(name)?)))
    }
    pub fn models(&self) -> PathBuf {
        self.root.join("models")
    }

    pub fn load(&mut self, name: &str) -> Result<Vec<String>, String> {
        let path = self.scene_path(name)?;
        let scene = Scene::load(&path)?;
        self.on_disk = std::fs::read(&path).ok();
        let warnings = self.need_models(&scene).err().into_iter().collect();
        (self.saved, self.scene, self.file) = (scene.clone(), scene, name.into());
        (self.undo, self.redo, self.before, self.selected) = (vec![], vec![], None, None);
        self.revision += 1;
        if crate::arms::is_old(&self.scene, &self.library) {
            self.carry_again().err().into_iter().for_each(|e| eprintln!("{e}"));
        }
        Ok(warnings)
    }

    /// Bring models and the open scene in line with skins and charms that have changed.
    pub fn gear_changed(&mut self) -> Result<(), String> {
        let now = (self.skins.revision, self.charms.revision);
        let old = std::mem::replace(&mut self.gear, now);
        if old == now {
            return Ok(());
        }
        let folder = self.models();
        let changed: Vec<String> = self.library.skins.iter().filter(|(n, s)| self.skins.get(n).is_some_and(|new| new != *s)).map(|s| s.0.clone()).collect();
        let charms = old.1 != now.1 && self.library.models.iter().any(|m| m.0.starts_with(&crate::arms::charm::model_name("")));
        if changed.is_empty() && !charms {
            return Ok(());
        }
        let library = Rc::make_mut(&mut self.library);
        for name in &changed {
            let new = self.skins.find(name)?;
            // Only what it does is different, and not how it looks.
            if let Some(s) = library.skins.iter_mut().find(|s| s.0 == *name && s.1.same_look(&new)) {
                s.1 = new;
                continue;
            }
            library.remake_gear(&folder, Some(name))?;
        }
        if charms {
            library.remake_gear(&folder, None)?;
        }
        self.assets_revision += 1;
        self.revision += 1;
        if charms || crate::arms::is_old(&self.scene, &self.library) {
            self.carry_again()?;
        }
        Ok(())
    }
    /// Give the player the same weapons again, made anew. It is no change that a person has to save or can take back.
    fn carry_again(&mut self) -> Result<(), String> {
        let op = crate::arms::again(&self.scene);
        if op["list"].as_array().is_none_or(|l| l.is_empty()) {
            return Ok(());
        }
        let same = !self.unsaved();
        self.load_for(std::slice::from_ref(&op))?;
        crate::arms::change(&mut self.scene, &op, &self.library)?;
        if same {
            self.saved = self.scene.clone();
        }
        self.revision += 1;
        Ok(())
    }

    /// Begin a new scene under a name that isn't taken yet. The one that was open stays as it was saved.
    /// Load the models that these changes name. Returns with an error if one can't be found.
    pub fn load_for(&mut self, ops: &[Value]) -> Result<(), String> {
        let folder = self.root.join("models");
        let whole: Vec<Value> = ops.iter().map(|op| crate::lanes::change::whole(&self.scene, op)).collect();
        // A map seen from above has water, which is a surface.
        let maps = whole.iter().flat_map(|op| [op, &op["map"]]).filter(|m| m["layout"] == "classic");
        for s in maps.flat_map(|m| crate::lanes::ops(m).unwrap_or_default()).filter_map(|o| o["object"]["surface"].as_str().map(String::from)).collect::<std::collections::BTreeSet<_>>() {
            if self.library.find_surface(&s).is_none() && Rc::make_mut(&mut self.library).need_surface(&self.root.join("materials"), &s)? {
                self.assets_revision += 1;
            }
        }
        let names: Vec<String> = whole.iter().flat_map(|op| if op["op"] == "plan" { crate::plan::models_of(&self.scene, op) } else { models_of(op) }).collect();
        self.make_blocks(names.iter().map(|n| n.as_str()));
        for name in names {
            if Rc::make_mut(&mut self.library).need(&folder, &name)? {
                self.assets_revision += 1;
            }
        }
        Ok(())
    }

    /// Let every figure that is loaded have what it has been given, and nothing else. Returns whether that changes anybody.
    pub fn learn_motions(&mut self, root: &Path) -> bool {
        use crate::motion::give;
        let given = give::given(root);
        let for_all = given.get(give::EVERYBODY).is_some_and(|m| !m.is_empty());
        let mut any = false;
        for (name, model) in &mut Rc::make_mut(&mut self.library).models {
            if model.rig.as_ref().is_some_and(|r| r.bare.is_some() || r.limbs.is_some() && (for_all || given.contains_key(name))) {
                give::dress(root, name, model);
                any = true;
            }
        }
        self.assets_revision += any as u64;
        any
    }

    fn make_blocks<'a>(&mut self, names: impl Iterator<Item = &'a str> + Clone) {
        if names.clone().any(|n| crate::assets::Library::is_made(n) && self.library.find(n).is_none()) {
            let folder = self.models();
            let library = Rc::make_mut(&mut self.library);
            let made = library.make_blocks(Some(&folder), names);
            let first = library.models.len() - made;
            for (name, model) in &mut library.models[first..] {
                crate::motion::give::dress(&self.root, name, model);
            }
            self.assets_revision += made as u64;
        }
    }

    /// Put a starter game in the place of the open scene. It is not saved yet.
    pub fn start_game(&mut self, game: &str, style: Option<&str>, title: Option<&str>, file: Option<&str>) -> Result<&'static Starter, String> {
        let starter = crate::starters::find(game).ok_or_else(|| {
            let all: Vec<_> = crate::starters::ALL.iter().map(|s| s.name).collect();
            format!("there is no starter game '{game}'. There are: {}", all.join(", "))
        })?;
        let file = file.map_or(Ok(starter.name), crate::assets::plain_name)?;
        let ops = starter.ops(style);
        let ops = ops.iter().map(|op| self.resolve(op)).collect::<Result<Vec<_>, _>>()?;
        self.load_for(&ops)?;
        let mut scene = starter.scene(&ops, &self.library)?;
        if let Some(t) = title {
            scene.name = t.into();
        }
        self.begin(scene, file);
        Ok(starter)
    }

    /// A scene from somewhere else in the place of the open one. It is not saved yet.
    pub fn take_scene(&mut self, scene: Scene, name: &str) -> Result<(), String> {
        self.need_models(&scene)?;
        self.begin(scene, name);
        Ok(())
    }

    fn begin(&mut self, scene: Scene, name: &str) {
        let taken = self.scenes();
        let free = std::iter::once(name.to_string()).chain((2..).map(|i| format!("{name}-{i}"))).find(|n| !taken.contains(n));
        (self.scene, self.saved, self.file) = (scene, Scene::default(), free.unwrap_or_else(|| name.into()));
        (self.undo, self.redo, self.before, self.selected) = (vec![], vec![], None, None);
        self.on_disk = None;
        self.revision += 1;
    }

    pub fn save(&mut self, name: Option<&str>) -> Result<String, String> {
        let name = name.unwrap_or(&self.file).to_string();
        let path = self.scene_path(&name)?;
        std::fs::create_dir_all(self.root.join("scenes")).map_err(|e| e.to_string())?;
        // Another test, or a person, may have the same scene open.
        let now = std::fs::read(&path).ok();
        if name == self.file && now.is_some() && now != self.on_disk {
            self.on_disk = now;
            return Err(format!("somebody else has changed scenes/{name}.json since it was opened here. Save under another name to keep both, or save again to replace it"));
        }
        self.scene.save(&path)?;
        self.on_disk = std::fs::read(&path).ok();
        self.saved = self.scene.clone();
        self.differs.set((u64::MAX, false));
        self.file = name;
        Ok(format!("scenes/{}.json", self.file))
    }

    /// The open scene as its file has it, if it has one.
    pub fn saved(&self) -> Option<&Scene> {
        self.on_disk.as_ref().map(|_| &self.saved)
    }
    pub fn unsaved(&self) -> bool {
        // The editor asks several times for every picture, and large scenes take a while to compare.
        let (known, answer) = self.differs.get();
        if known == self.revision {
            return answer;
        }
        let answer = self.scene != self.saved;
        self.differs.set((self.revision, answer));
        answer
    }

    /// Forget all changes since the scene was last saved.
    pub fn give_up(&mut self) {
        self.scene = self.saved.clone();
        (self.undo, self.redo, self.before, self.selected) = (vec![], vec![], None, None);
        self.revision += 1;
    }

    pub fn rename(&mut self, name: String) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.name = name;
        self.revision += 1;
    }

    pub fn scenes(&self) -> Vec<String> {
        self.names("scenes", &["json"])
    }
    pub fn model_files(&self) -> Vec<String> {
        let mut names = self.names("models", &["json", "stl"]);
        names.extend(self.folders("models", "model.bin"));
        names.extend(self.folders("models", crate::drawing::FILE));
        names.extend(self.names("characters", &["json"]).iter().map(|n| format!("{}{n}", crate::character::PREFIX)));
        names.sort();
        names
    }
    /// Materials made from pictures.
    pub fn material_files(&self) -> Vec<String> {
        self.folders("materials", "material.json")
    }
    /// Those of the project, and then the ready ones that it has none of its own for.
    pub fn all_materials(&self) -> Vec<String> {
        let mut all = self.material_files();
        let ready: Vec<String> = crate::materials::ALL.iter().map(|r| r.name.to_string()).filter(|n| !all.contains(n)).collect();
        all.extend(ready);
        all
    }
    /// Choose single graphics options of the project, and keep them.
    pub fn set_detail(&mut self, d: crate::detail::Detail) -> Result<(), String> {
        d.check()?;
        self.detail = d;
        self.revision += 1;
        d.save(&self.root)
    }
    /// Something outside the scene has changed, so that whoever shows it has to look again.
    pub fn touch(&mut self) {
        self.revision += 1;
    }
    /// The effects of the open scene as they look at this time, while nobody plays.
    pub fn scene_effects(&self, time: f64) -> Vec<crate::vfx::draw::Item> {
        let (revision, any) = self.has_effects.get();
        let any = if revision == self.revision { any } else { self.scene.objects.iter().any(|o| o.effect.is_some()) };
        self.has_effects.set((self.revision, any));
        if any { crate::vfx::show::of_scene(&self.scene, &self.effects, time) } else { vec![] }
    }
    /// Whether a game of this scene will show effects.
    pub fn plays_effects(&self) -> bool {
        let s = &self.scene;
        let scripts = s.scripts.iter().chain(s.objects.iter().filter_map(|o| o.script.as_ref())).collect::<std::collections::BTreeSet<_>>();
        s.objects.iter().any(|o| o.effect.is_some()) || scripts.into_iter().any(|n| crate::script::source(&self.scripts(), n).is_ok_and(|t| t.contains("effect")))
    }
    /// The folder with the project's scripts.
    pub fn scripts(&self) -> PathBuf {
        self.root.join("scripts")
    }
    /// The project's own sound files.
    pub fn sounds(&self) -> PathBuf {
        self.root.join("sounds")
    }
    pub fn menus(&self) -> PathBuf {
        self.root.join("menus")
    }
    pub fn script_files(&self) -> Vec<String> {
        let mut all = self.names("scripts", &["luau"]);
        all.extend(crate::ready::ALL.iter().map(|r| r.name.to_string()));
        all.sort();
        all.dedup();
        all
    }
    /// The graphics styles to choose from: the ready-made ones, then the project's own.
    /// One of the project's own takes the place of a ready-made one with the same name.
    pub fn graphics_styles(&self) -> Vec<(String, String)> {
        let own = self.names("styles", &["json"]);
        let mut all: Vec<_> = look::built_in().into_iter().filter(|s| !own.iter().any(|o| o == s.name)).map(|s| (s.name.into(), s.about.into())).collect();
        all.extend(own.into_iter().map(|n| {
            let about = self.style_file(&n).map_or_else(|e| format!("can't be used: {e}"), |s| s.about);
            (n, about)
        }));
        all
    }
    fn style_file(&self, name: &str) -> Result<look::Saved, String> {
        let text = std::fs::read_to_string(self.root.join("styles").join(format!("{}.json", plain_name(name)?))).map_err(|e| e.to_string())?;
        let saved: look::Saved = serde_json::from_str(&text).map_err(|e| format!("styles/{name}.json: {e}"))?;
        saved.environment.check()?;
        Ok(saved)
    }
    pub fn graphics_style(&self, name: &str) -> Result<Environment, String> {
        if self.root.join("styles").join(format!("{}.json", plain_name(name)?)).is_file() {
            return Ok(self.style_file(name)?.environment);
        }
        look::built_in().into_iter().find(|s| s.name == name).map(|s| s.environment).ok_or_else(|| {
            let names: Vec<String> = self.graphics_styles().into_iter().map(|s| s.0).collect();
            format!("there is no graphics style called '{name}'. There are: {}", names.join(", "))
        })
    }
    /// Keep the look of the open scene as a style for others.
    pub fn save_graphics_style(&self, name: &str, about: &str) -> Result<(), String> {
        let folder = self.root.join("styles");
        let file = folder.join(format!("{}.json", plain_name(name)?));
        let saved = look::Saved { about: about.into(), environment: self.scene.environment.clone() };
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        std::fs::write(file, serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
    /// Write out what a change means here: a style's name becomes its settings.
    pub fn resolve(&self, op: &Value) -> Result<Value, String> {
        let mut op = op.clone();
        // A map of lanes brings the style of its scenery with it.
        if let Some((name, own)) = crate::lanes::style(&op) {
            (op["style"], op["environment"]) = (name, own);
        }
        if op["op"] == "match" && op["map"].is_object() {
            let mut map = op["map"].clone();
            map["op"] = json!("lanes");
            // Both layouts have sceneries of their own.
            let layout = crate::lanes::change::has(&self.scene).and_then(|id| self.scene.get(id)).map(|o| o.data.get("made").map_or(Value::Null, |m| m["from"]["layout"].clone()));
            if let Some(layout) = layout.filter(|l| !l.is_null() && map["layout"].is_null()) {
                map["layout"] = layout;
            }
            op["map"] = self.resolve(&map)?;
        }
        if let Some(name) = op["style"].as_str() {
            let Value::Object(mut all) = json!(self.graphics_style(name)?) else { return Err("internal error".into()) };
            if let Some(own) = op["environment"].as_object() {
                merge(&mut all, own);
            }
            op["environment"] = Value::Object(all);
        }
        Ok(op)
    }

    pub fn names(&self, folder: &str, endings: &[&str]) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.root.join(folder))
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| endings.iter().any(|x| e == *x)))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            .collect();
        names.sort();
        names
    }

    /// Folders inside `folder` that hold this file.
    pub fn folders(&self, folder: &str, file: &str) -> Vec<String> {
        let all = std::fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten();
        let mut names: Vec<String> =
            all.filter(|f| f.path().join(file).is_file()).filter_map(|f| Some(f.file_name().to_str()?.to_string())).filter(|n| plain_name(n).is_ok()).collect();
        names.sort();
        names
    }

    fn need_models(&mut self, scene: &Scene) -> Result<(), String> {
        let folder = self.models();
        let mut problem = Ok(());
        let materials = self.root.join("materials");
        for name in scene.objects.iter().filter_map(|o| o.surface.as_deref()) {
            if self.library.find_surface(name).is_some() {
                continue;
            }
            match Rc::make_mut(&mut self.library).need_surface(&materials, name) {
                Ok(_) => self.assets_revision += 1,
                Err(e) => problem = Err(e),
            }
        }
        self.make_blocks(scene.objects.iter().filter(|o| o.shape == Shape::Model).filter_map(|o| o.model.as_deref()));
        for o in scene.objects.iter().filter(|o| o.shape == Shape::Model) {
            let result = match &o.model {
                Some(name) => Rc::make_mut(&mut self.library).need(&folder, name),
                None => Err(format!("'{}' has the shape 'model', so it needs a model name", o.name)),
            };
            match result {
                Ok(true) => self.assets_revision += 1,
                Ok(false) => {}
                Err(e) => problem = Err(e),
            }
            if let (Some(name), Some(r)) = (o.animation.as_deref().filter(|a| *a != "none"), self.library.rig(o))
                && r.find(name).is_none()
            {
                problem = Err(crate::rig::no_such(r, name));
            }
        }
        problem
    }

    pub fn import_model(&mut self, name: &str, source: &Path, how: Reading) -> Result<Value, String> {
        let folder = self.models();
        let notes = Rc::make_mut(&mut self.library).import(&folder, name, source, how)?;
        self.assets_revision += 1;
        self.revision += 1;
        let mut about = self.model_info(name, true);
        if !notes.is_empty() {
            about["notes"] = json!(notes);
        }
        Ok(about)
    }

    /// Read these models again if they are loaded, because their files have changed.
    pub fn renew(&mut self, names: &[String]) {
        let folder = self.models();
        if Rc::make_mut(&mut self.library).renew(&folder, names) {
            self.assets_revision += 1;
            self.revision += 1;
        }
    }

    /// Give a model the animations of other files. A folder stands for all files in it.
    pub fn import_animations(&mut self, model: &str, source: &Path, call: Option<&str>) -> Result<Value, String> {
        self.library_has(model)?;
        let mut files = vec![source.to_path_buf()];
        if source.is_dir() {
            let ending = |f: &PathBuf| f.extension().and_then(|e| e.to_str()).is_some_and(|e| ["fbx", "glb", "gltf"].contains(&e.to_lowercase().as_str()));
            files = std::fs::read_dir(source).map_err(|e| e.to_string())?.flatten().map(|f| f.path()).filter(ending).collect();
            files.sort();
            if files.is_empty() {
                return Err("there is no FBX or GLB file in this folder".into());
            }
        }
        let folder = self.models();
        let (mut added, mut problems) = (vec![], vec![]);
        let call = call.filter(|_| files.len() == 1);
        for f in &files {
            match Rc::make_mut(&mut self.library).import_motion(&folder, model, f, call) {
                Ok(names) => added.extend(names),
                Err(e) if files.len() == 1 => return Err(e),
                Err(e) => problems.push(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        let root = self.root.clone();
        self.learn_motions(&root);
        self.assets_revision += 1;
        self.revision += 1;
        let mut about = self.model_info(model, false);
        about["added"] = json!(added);
        if !problems.is_empty() {
            about["notes"] = json!(problems);
        }
        Ok(about)
    }

    /// The settings of a character, as its file has them.
    pub fn character(&self, full: &str) -> Result<crate::character::Character, String> {
        crate::character::Character::read(&crate::character::text(&self.models(), full)?)
    }

    /// Write down exactly these settings for a character. Its model is made and shown by itself.
    pub fn keep_character(&mut self, full: &str, c: &crate::character::Character) -> Result<(), String> {
        c.check()?;
        let path = crate::character::file(&self.models(), full)?;
        let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("the character could not be saved: {e}"))
    }
    /// Use this model for a character from now on.
    pub fn show_character(&mut self, full: &str, mut model: crate::assets::Model) {
        crate::motion::give::dress(&self.root, full, &mut model);
        let library = Rc::make_mut(&mut self.library);
        let new = model.size;
        match library.find(full) {
            Some(i) => {
                let old = std::mem::replace(&mut library.models[i].1, model).size;
                // Those that stand in the scene grow with it, from their feet.
                for o in self.scene.objects.iter_mut().filter(|o| o.model.as_deref() == Some(full)) {
                    let size = Vec3::from(o.size) / old * new;
                    o.position[1] += (size.y - o.size[1]) * 0.5;
                    o.size = size.to_array();
                }
            }
            None => library.models.push((full.into(), model)),
        }
        self.assets_revision += 1;
        self.revision += 1;
    }
    /// Give a character another name, also where it stands in the open scene. Returns its new full name.
    pub fn rename_character(&mut self, full: &str, name: &str) -> Result<String, String> {
        let new = format!("{}{}", crate::character::PREFIX, plain_name(name)?);
        let (from, to) = (crate::character::file(&self.models(), full)?, crate::character::file(&self.models(), &new)?);
        if to.exists() {
            return Err(format!("There is already somebody called {name}"));
        }
        let quoted = format!("\"{full}\"");
        if let Some(s) = self.scenes().into_iter().find(|s| *s != self.file && std::fs::read_to_string(self.root.join("scenes").join(format!("{s}.json"))).is_ok_and(|t| t.contains(&quoted))) {
            return Err(format!("The scene {s} uses this name, so it can't change"));
        }
        std::fs::rename(from, to).map_err(|e| format!("the name could not be changed: {e}"))?;
        if let Some(m) = Rc::make_mut(&mut self.library).models.iter_mut().find(|m| m.0 == full) {
            m.0 = new.clone();
        }
        let _ = self.edit(|s, _| {
            for o in s.objects.iter_mut().filter(|o| o.model.as_deref() == Some(full)) {
                o.model = Some(new.clone());
            }
            Ok(())
        });
        self.assets_revision += 1;
        self.revision += 1;
        Ok(new)
    }

    /// Make a character, or change the settings given and keep the others. A setting of null goes back to its default.
    /// `start_from` is another character to begin with.
    pub fn make_character(&mut self, name: &str, settings: &Value, start_from: Option<&str>) -> Result<Value, String> {
        use crate::character::{Character, PREFIX, file, text};
        let full = |name: &str| format!("{PREFIX}{}", name.strip_prefix(PREFIX).unwrap_or(name));
        let (from, full) = (full(start_from.unwrap_or(name)), full(name));
        let path = file(&self.models(), &full)?;
        let mut all = match text(&self.models(), &from) {
            Ok(text) => serde_json::from_str::<Map<String, Value>>(&text).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(_) if start_from.is_some() => return Err(format!("there is no character {from} to start from")),
            Err(_) => Map::new(),
        };
        match settings {
            Value::Object(s) => merge(&mut all, s),
            Value::Null => {}
            _ => return Err("the settings must be a set of fields".into()),
        }
        let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
        let character = Character::read(&text)?;
        let model = character.make_in(&self.root)?;
        std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| std::fs::write(&path, text)).map_err(|e| format!("the character could not be saved: {e}"))?;
        self.show_character(&full, model);
        let mut about = self.model_info(&full, false);
        about["settings"] = json!(character);
        Ok(about)
    }

    /// A piece of clothing is new or has changed: those who wear it get it on, and so does `on`.
    pub fn wear(&mut self, piece: &str, on: &[String]) -> Result<Value, String> {
        use crate::character::{PREFIX, file, text};
        let full = |n: &String| format!("{PREFIX}{}", n.strip_prefix(PREFIX).unwrap_or(n));
        let (models, info) = (self.models(), crate::clothes::info(&self.root, piece)?);
        for name in on.iter().map(full) {
            let mut c = crate::character::Character::read(&text(&models, &name)?)?;
            if !c.outfit.pieces.iter().any(|p| p.name == piece) {
                // It takes the place of what was worn there.
                let root = self.root.clone();
                c.outfit.pieces.retain(|p| info.replaces == crate::clothes::Replaces::Nothing || crate::clothes::info(&root, &p.name).is_ok_and(|i| i.replaces != info.replaces));
                c.outfit.pieces.push(crate::clothes::Worn { name: piece.into(), color: None, detail: None, trim: None });
            }
            let model = c.make_in(&self.root)?;
            let path = file(&models, &name)?;
            std::fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(|e| e.to_string())?;
            self.keep_character(&name, &c)?;
            self.show_character(&name, model);
        }
        let all = crate::clothes::wearers(&self.root, piece);
        for name in &all {
            if on.iter().any(|o| full(o) == *name) || self.library.find(name).is_none() {
                continue;
            }
            let model = crate::character::load(&models, name)?;
            self.show_character(name, model);
        }
        Ok(json!(all.iter().map(|n| &n[PREFIX.len()..]).collect::<Vec<_>>()))
    }

    fn library_has(&mut self, model: &str) -> Result<(), String> {
        let folder = self.models();
        if Rc::make_mut(&mut self.library).need(&folder, model)? {
            self.assets_revision += 1;
        }
        Ok(())
    }

    /// Make a material from a folder with pictures. `settings` are fields of its `material.json`.
    pub fn import_material(&mut self, name: &str, source: &Path, settings: &Value, normals_down: bool) -> Result<Value, String> {
        let own = settings.as_object().cloned().unwrap_or_default();
        let mut checked = Ok(());
        let folder = self.root.join("materials");
        let mut library = (*self.library).clone();
        library.import_surface(&folder, name, source, |s| {
            let Value::Object(mut all) = json!(s.info) else { return };
            merge(&mut all, &own);
            match serde_json::from_value(Value::Object(all)) {
                Ok(info) => s.info = info,
                Err(e) => checked = Err(format!("material setting: {e}")),
            }
        }, normals_down)?;
        checked?;
        self.library = Rc::new(library);
        self.assets_revision += 1;
        self.revision += 1;
        Ok(self.material_info(name))
    }

    pub fn material_info(&self, name: &str) -> Value {
        let text = std::fs::read_to_string(self.root.join("materials").join(name).join("material.json"));
        let mut v: Value = match (text, crate::materials::find(name)) {
            (Ok(t), _) => serde_json::from_str(&t).unwrap_or_default(),
            (_, Some(r)) => json!(r.info()),
            _ => json!({}),
        };
        v["name"] = json!(name);
        v
    }

    pub fn model_info(&self, name: &str, parts: bool) -> Value {
        let Some(m) = self.library.find(name).map(|i| &self.library.models[i].1) else {
            return json!({ "name": name, "loaded": false });
        };
        let mut v = json!({
            "name": name,
            "loaded": true,
            "size_m": m.size.to_array(),
            "triangles": m.mesh.indices.len() / 3,
            "part_count": m.parts.len(),
        });
        if let Some(d) = &m.drawing {
            v["drawing"] = json!(if d.about.is_empty() { "flat pictures in layers" } else { &d.about });
            v["triangles"] = json!(d.indices.len() / 3);
        }
        if let Some(r) = &m.rig {
            v["bones"] = json!(r.bones.len());
            v["animations"] = json!(r.clips.iter().map(|c| {
                let round = |v: f32| (v * 100.0).round() / 100.0;
                if c.speed > 0.0 { json!({ "name": c.name, "seconds": round(c.seconds), "walks_m_per_s": round(c.speed) }) } else { json!({ "name": c.name, "seconds": round(c.seconds) }) }
            }).collect::<Vec<_>>());
            if !r.hinges.is_empty() {
                v["joints"] = json!(r.hinges.iter().filter(|h| h.follows.is_none()).map(|h| json!({ "name": h.name, "moves": if h.slides { "metres" } else { "degrees" }, "from": h.low, "to": h.high, "now": h.rest })).collect::<Vec<_>>());
            }
        }
        if parts {
            v["parts"] = json!(m.parts.iter().take(100).collect::<Vec<_>>());
        }
        v
    }

    pub fn import_style(&mut self, source: &Path) -> Result<&Style, String> {
        let text = std::fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
        let style = Style::from_tokens(&text)?;
        let text = serde_json::to_string_pretty(&style).map_err(|e| e.to_string())?;
        std::fs::write(self.root.join("style.json"), text).map_err(|e| e.to_string())?;
        self.style = style;
        self.assets_revision += 1;
        self.revision += 1;
        Ok(&self.style)
    }

    // Changes

    fn push_undo(&mut self, old: Scene) {
        self.undo.push(old);
        if self.undo.len() > UNDO_LEVELS {
            self.undo.remove(0);
        }
        self.trim_land();
        self.redo.clear();
        self.revision += 1;
    }

    /// Land is large, so very many changes of all of it can't be kept.
    fn trim_land(&mut self) {
        let (mut sum, mut newer) = (0, self.scene.land.as_ref());
        for i in (0..self.undo.len()).rev() {
            let land = self.undo[i].land.as_ref();
            sum += land.map_or(0, |l| l.weight(newer));
            if sum > LAND_KEPT {
                self.undo.drain(..=i);
                return;
            }
            newer = land.or(newer);
        }
    }

    /// Change the scene as one undo step. Nothing changes if any part of it fails.
    pub fn edit<R>(&mut self, change: impl FnOnce(&mut Scene, &Library) -> Result<R, String>) -> Result<R, String> {
        self.commit();
        let mut new = self.scene.clone();
        let result = change(&mut new, &self.library)?;
        new.check()?;
        self.need_models(&new)?;
        if new != self.scene {
            let old = std::mem::replace(&mut self.scene, new);
            self.push_undo(old);
        }
        if self.selected.is_some_and(|id| self.scene.get(id).is_none()) {
            self.selected = None;
        }
        Ok(result)
    }

    /// Change one object while a mouse button or a text field is still in use.
    /// Everything up to the next `commit` becomes one undo step.
    pub fn edit_live(&mut self, object: Object) {
        if check_object(&object).is_err() || self.scene.get(object.id).is_none_or(|o| *o == object) {
            return;
        }
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        if let Some(o) = self.scene.get_mut(object.id) {
            *o = object;
        }
        self.revision += 1;
    }
    pub fn edit_environment(&mut self, environment: Environment) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.environment = environment;
        self.revision += 1;
    }
    pub fn edit_shooter(&mut self, rules: Option<Box<crate::shooter::Rules>>) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.shooter = rules;
        self.revision += 1;
    }
    pub fn edit_sound(&mut self, sound: crate::scene::SoundSettings) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.sound = sound;
        self.revision += 1;
    }
    /// Change the land while a mouse button is still down.
    pub fn edit_land(&mut self, change: impl FnOnce(&mut crate::land::Land)) {
        if self.scene.land.is_none() {
            return;
        }
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.land.as_mut().map(change);
        self.revision += 1;
    }
    /// Change anything while a mouse button is still down. Nothing changes if it fails.
    pub fn edit_all_live<R>(&mut self, change: impl FnOnce(&mut Scene, &Library) -> Result<R, String>) -> Result<R, String> {
        let old = self.scene.clone();
        let done = change(&mut self.scene, &self.library).and_then(|r| self.scene.check().map(|()| r));
        if done.is_err() {
            self.scene = old;
        } else {
            self.before.get_or_insert(old);
            self.revision += 1;
        }
        done
    }
    /// The brush was lifted: what stands on the land goes along, and all of it is one undo step.
    pub fn land_done(&mut self) {
        if let Some(old) = self.before.as_ref().and_then(|b| b.land.clone()) {
            crate::land::follow(&mut self.scene, Some(&old));
            self.revision += 1;
        }
        self.commit();
    }
    pub fn edit_menus(&mut self, menus: crate::scene::MenuSettings) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.menus = menus;
        self.revision += 1;
    }
    pub fn edit_rules(&mut self, player: PlayerSettings, scripts: Vec<String>) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        (self.scene.player, self.scene.scripts) = (player, scripts);
        self.revision += 1;
    }
    pub fn edit_feet(&mut self, feet: bool) {
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.feet = feet;
        self.revision += 1;
    }
    /// Change one cutscene, as `edit_live` does for an object.
    pub fn edit_cutscene(&mut self, i: usize, cut: crate::cutscene::Cutscene) {
        let twice = self.scene.cutscenes.iter().enumerate().any(|(k, c)| k != i && c.name == cut.name);
        if twice || cut.check().is_err() || self.scene.cutscenes.get(i).is_none_or(|c| *c == cut) {
            return;
        }
        if self.before.is_none() {
            self.before = Some(self.scene.clone());
        }
        self.scene.cutscenes[i] = cut;
        self.revision += 1;
    }
    pub fn commit(&mut self) {
        if let Some(old) = self.before.take()
            && old != self.scene
        {
            self.push_undo(old);
        }
    }

    /// Take back what was changed since the last undo step, as if it had never been.
    pub fn give_back(&mut self) {
        if let Some(old) = self.before.take() {
            self.scene = old;
            self.after_undo();
        }
    }
    /// The last undo step goes on: what follows belongs to it until the next `commit`.
    pub fn go_on(&mut self) {
        if self.before.is_none() {
            self.before = self.undo.pop();
        }
    }

    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(old) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.scene, old));
        self.after_undo()
    }
    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(new) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.scene, new));
        self.after_undo()
    }
    fn after_undo(&mut self) -> bool {
        self.revision += 1;
        if self.selected.is_some_and(|id| self.scene.get(id).is_none()) {
            self.selected = None;
        }
        true
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.before.is_some()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // Drawing. While playing, the scene is the game's own copy, which scripts can change.

    /// `figures` are the poses and faces of what is moving. Everything else with bones stands still. All of them are added to `shown`.
    pub fn items(&self, objects: &[Object], poses: &HashMap<u32, (Vec3, Quat)>, figures: &HashMap<u32, (Figure, Face)>, shown: &mut Vec<Figure>) -> Vec<DrawItem> {
        // Looked up for every object many times a second, so not by going through the list each time.
        let models: HashMap<&str, usize> = self.library.models.iter().enumerate().map(|(i, m)| (m.0.as_str(), i)).collect();
        objects
            .iter()
            .filter(|o| o.visible && !o.asleep)
            .filter_map(|o| {
                let mesh = match o.shape {
                    Shape::Model => DRAWN.len() + *models.get(o.model.as_deref()?)?,
                    s => DRAWN.iter().position(|d| *d == s)?,
                };
                let (pos, rot) = poses.get(&o.id).copied().unwrap_or((o.pos(), o.quat()));
                let rig = mesh.checked_sub(DRAWN.len()).and_then(|m| self.library.models[m].1.rig.as_ref()).filter(|r| r.moves());
                // Drawn figures are not made of a surface, so they have a brightness and no face number.
                let faced = rig.is_some() && mesh.checked_sub(DRAWN.len()).is_some_and(|m| self.library.models[m].1.drawing.is_none());
                let pose = rig.map(|r| {
                    shown.push(figures.get(&o.id).map(|f| f.0.clone()).unwrap_or_else(|| r.still(o.animation.as_deref(), &o.joints)));
                    shown.len() - 1
                });
                Some(DrawItem {
                    pose,
                    mesh,
                    material: o.material,
                    skin: if o.shape == Shape::Model { None } else { o.surface.as_deref().and_then(|s| self.library.find_surface(s)) },
                    pos,
                    rot,
                    scale: o.scale(),
                    // Solid figures don't glow. They have a face instead.
                    glow: if faced { figures.get(&o.id).map_or(0.0, |f| f.1.shown as f32) } else if o.shape == Shape::Model || matches!(o.material, Material::EmberBasalt | Material::Glowing) { o.glow } else { 0.0 },
                    element: self.style.element(&o.element).unwrap_or(0),
                    tint: o.tint,
                    finish: o.finish.map_or(0, |f| f.packed()),
                    seed: o.id,
                    face: figures.get(&o.id).and_then(|f| f.1.wanted).unwrap_or(0),
                    shadow: o.shadow,
                })
            })
            .collect()
    }

    /// Pebbles, chips and broken edges, where the look asks for them.
    pub fn strew<'a>(&self, strewn: &'a mut crate::strew::Strewn, scene: &Scene) -> &'a [DrawItem] {
        strewn.update(scene, |s| self.library.find_surface(s));
        &strewn.items
    }

    pub fn lights(&self, objects: &[Object], poses: &HashMap<u32, (Vec3, Quat)>) -> Vec<LightItem> {
        let own = objects.iter().filter(|o| o.visible && !o.asleep).filter_map(|o| {
                let l = o.light.as_ref()?;
                let (pos, rot) = poses.get(&o.id).copied().unwrap_or((o.pos(), o.quat()));
                let element = l.element.as_deref().and_then(|e| self.style.element(e));
                let color = element.map_or(l.color, |e| self.style.elements[e].mid);
                Some(LightItem {
                    kind: l.kind,
                    pos,
                    dir: rot * Vec3::NEG_Y,
                    color: color.linear() * l.intensity,
                    range: l.range,
                    angle: l.angle,
                    shadows: l.shadows,
                    bounce: l.bounce,
                })
            });
        // Building blocks bring their own lamps. The glow of the object is their strength.
        let built_in = objects.iter().filter(|o| o.visible && !o.asleep && o.glow > 0.0 && o.shape == Shape::Model).flat_map(|o| {
            let model = o.model.as_deref().and_then(|m| self.library.find(m)).map(|i| &self.library.models[i].1);
            let (pos, rot) = poses.get(&o.id).copied().unwrap_or((o.pos(), o.quat()));
            model.into_iter().flat_map(move |m| {
                let k = o.scale() / m.size;
                let size = k.element_product().cbrt();
                m.lamps.iter().map(move |l| LightItem {
                    kind: LightKind::Point,
                    pos: pos + rot * ((l.at - m.centre) * k),
                    dir: Vec3::NEG_Y,
                    color: l.color.linear() * l.intensity * o.glow * size * size,
                    range: l.range * size.max(0.3),
                    angle: 80.0,
                    shadows: false,
                    bounce: true,
                })
            })
        });
        own.chain(built_in).collect()
    }

    /// The inside of the room around the start point, found from the fixed walls.
    pub fn room(&self) -> (Vec3, Vec3) {
        room(&self.scene)
    }
}

/// Lay the fields of `patch` over `old`. A null clears a field. Lights are merged field by field.
pub fn merge(old: &mut Map<String, Value>, patch: &Map<String, Value>) {
    for (k, v) in patch {
        match (old.get_mut(k), v) {
            (_, Value::Null) => {
                old.remove(k);
            }
            (Some(Value::Object(o)), Value::Object(p)) => merge(o, p),
            _ => {
                old.insert(k.clone(), v.clone());
            }
        }
    }
}

/// The free space around the start, up to the walls. Open scenes go on far beyond it.
pub fn room(scene: &Scene) -> (Vec3, Vec3) {
    let from = Vec3::from(scene.spawn) + Vec3::Y;
    let (mut low, mut high) = (Vec3::splat(-1000.0), Vec3::splat(1000.0));
    for o in scene.objects.iter().filter(|o| o.locked && o.shape == Shape::Box && o.rotation == [0.0; 3]) {
        let (a, b) = (o.pos() - o.scale() * 0.5, o.pos() + o.scale() * 0.5);
        for axis in 0..3 {
            let covers = (0..3).all(|i| i == axis || (a[i] <= from[i] && from[i] <= b[i]));
            if covers && b[axis] <= from[axis] {
                low[axis] = low[axis].max(b[axis]);
            } else if covers && a[axis] >= from[axis] {
                high[axis] = high[axis].min(a[axis]);
            }
        }
    }
    (low, high)
}

/// Build an object from the fields an AI tool sent. `stand_on` puts the underside at that height.
pub fn patched(old: &Object, patch: &Value, library: &Library) -> Result<Object, String> {
    let mut patch = patch.as_object().ok_or("the object must be a set of fields")?.clone();
    let stand = patch.remove("stand_on").map(|v| v.as_f64().ok_or("stand_on must be a number")).transpose()?;
    patch.remove("id");
    let Value::Object(mut fields) = json!(old) else { return Err("internal error".into()) };
    merge(&mut fields, &patch);
    if patch.contains_key("model") && !patch["model"].is_null() {
        fields.insert("shape".into(), json!("model"));
    }
    let mut new: Object = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("object field: {e}"))?;
    if new.shape == Shape::Model
        && !patch.contains_key("size")
        && new.model != old.model
        && let Some(i) = new.model.as_deref().and_then(|m| library.find(m))
    {
        new.size = library.models[i].1.size.to_array();
    }
    if let Some(y) = stand {
        let m = glam::Mat3::from_quat(new.quat());
        let reach = Vec3::new(m.x_axis.y, m.y_axis.y, m.z_axis.y).abs().dot(new.scale()) * 0.5;
        new.position[1] = y as f32 + reach;
    }
    check_object(&new)?;
    Ok(new)
}

/// The most pieces that one row or scatter may add.
const MAX_AT_ONCE: usize = 5000;

/// How many different variants of a block a row or scatter uses.
fn kinds_of(op: &Value) -> u64 {
    op["variants"].as_u64().unwrap_or(3).clamp(1, 12)
}

/// All models that a change needs, so that they can be loaded before.
pub fn models_of(op: &Value) -> Vec<String> {
    if let Some(m) = op["object"]["model"].as_str() {
        return vec![m.into()];
    }
    if op["op"] == "weapons" {
        return crate::arms::models_of(op);
    }
    if op["op"] == "enemy" && op["id"].is_null() {
        return vec![full_name(&crate::foes::block(op), op["variant"].as_u64().unwrap_or(1))];
    }
    if op["op"] == "lanes" {
        let all: std::collections::BTreeSet<String> = crate::lanes::ops(op).unwrap_or_default().iter().flat_map(models_of).collect();
        return all.into_iter().collect();
    }
    if op["op"] == "match" {
        return crate::lanes::change::models(op);
    }
    if !matches!(op["op"].as_str(), Some("place" | "row" | "scatter")) {
        return vec![];
    }
    let one = op["block"].as_str().into_iter();
    let many = op["blocks"].as_array().into_iter().flatten().filter_map(|b| b.as_str());
    let variants: Vec<u64> = match op["variant"].as_u64() {
        Some(v) => vec![v],
        None if op["op"] == "place" => vec![1],
        None => (1..=kinds_of(op)).collect(),
    };
    one.chain(many).flat_map(|b| variants.iter().map(move |v| full_name(b, *v))).collect()
}

/// A block's name for people and tools is short. An imported model can stand in for a block.
fn full_name(block: &str, variant: u64) -> String {
    if crate::kit::find(block).is_some() { crate::kit::model_name(block, variant.min(u32::MAX as u64) as u32) } else if crate::arms::is(block) { crate::arms::full_name(block, variant) } else { block.into() }
}

/// A place to put something: on the land when no height is given.
pub fn spot_of(v: &Value, what: &str, scene: &Scene) -> Result<Vec3, String> {
    let mut at = place_of(v, what)?;
    if let (Some(l), Some(2)) = (&scene.land, v.as_array().map(Vec::len)) {
        at.y = l.height(Vec2::new(at.x, at.z));
    }
    Ok(at)
}

pub fn place_of(v: &Value, what: &str) -> Result<Vec3, String> {
    let n: Vec<f32> = v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
    match n[..] {
        [x, y, z] => Ok(Vec3::new(x, y, z)),
        [x, z] => Ok(Vec3::new(x, 0.0, z)),
        _ => Err(format!("'{what}' must be [x, y, z] with y on the ground, or [x, z]")),
    }
}

/// A block that stands with its origin at a place.
fn placed(op: &Value, at: &Value, yaw: f32, scale: f32, library: &Library) -> Result<Object, String> {
    let block = op["block"].as_str().ok_or("'block' must be the name of a building block, from list_blocks")?;
    if !(0.01..=1000.0).contains(&scale) {
        return Err("the scale must be from 0.01 to 1000".into());
    }
    let name = full_name(block, op["variant"].as_u64().unwrap_or(1));
    let model = &library.models[library.find(&name).ok_or_else(|| format!("there is no building block or model called '{block}'"))?].1;
    let foot = if model.drawing.is_some() {
        Vec3::Y * model.size.y * 0.5
    } else if name.starts_with(crate::kit::PREFIX) || crate::arms::is(&name) || name.starts_with(crate::character::PREFIX) { model.centre } else { Vec3::Y * model.size.y * 0.5 };
    let turn = Quat::from_rotation_y(yaw.to_radians());
    let base = Object {
        name: op["name"].as_str().unwrap_or(block).into(),
        shape: Shape::Model,
        model: Some(name),
        size: (model.size * scale).to_array(),
        position: (place_of(at, "at")? + turn * (foot * scale)).to_array(),
        rotation: [0.0, yaw, 0.0],
        ..Default::default()
    };
    if op["object"].is_null() { Ok(base) } else { patched(&base, &op["object"], library) }
}

/// Many blocks over an area, at chance places that keep apart from each other and from what is kept clear.
fn scatter(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    let blocks: Vec<&str> = op["blocks"].as_array().into_iter().flatten().chain([&op["block"]]).filter_map(|b| b.as_str()).collect();
    if blocks.is_empty() {
        return Err("'blocks' must be a list of building blocks, from list_blocks".into());
    }
    let (a, b) = (place_of(&op["from"], "from")?, place_of(&op["to"], "to")?);
    let count = op["count"].as_u64().ok_or("'count' must say how many")? as usize;
    if count > MAX_AT_ONCE {
        return Err(format!("the most at once is {MAX_AT_ONCE}"));
    }
    // Without a height, each one stands on the land, where it is level enough and of the right kind.
    let land = scene.land.clone().filter(|_| op["from"].as_array().is_some_and(|f| f.len() == 2));
    let steepest = (op["steepest"].as_f64().unwrap_or(35.0) as f32).to_radians().cos();
    let on = match (&land, &op["on"]) {
        (Some(l), v) if !v.is_null() => {
            let names = v.as_array().cloned().unwrap_or_else(|| vec![v.clone()]);
            Some(names.iter().map(|n| l.layer_named(n).map_err(|e| e.replace("'layer'", "'on'"))).collect::<Result<Vec<_>, _>>()?)
        }
        _ => None,
    };
    let apart = op["apart"].as_f64().unwrap_or(0.0) as f32;
    let sizes: Vec<f32> = op["scale"].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).map(|v| v as f32).collect();
    let (small, large) = match sizes[..] {
        [a, b] => (a, b),
        _ => op["scale"].as_f64().map_or((0.85, 1.2), |s| (s as f32, s as f32)),
    };
    let mut clear = vec![];
    for c in op["clear"].as_array().into_iter().flatten() {
        clear.push((place_of(&c["from"], "clear.from")?, place_of(&c["to"], "clear.to")?));
    }
    let mut seed = op["seed"].as_u64().unwrap_or(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut chance = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut used: Vec<Vec3> = vec![];
    let mut ids = vec![];
    for _ in 0..count * 20 {
        if ids.len() == count {
            break;
        }
        let mut at = Vec3::new(a.x + (b.x - a.x) * chance(), a.y, a.z + (b.z - a.z) * chance());
        let (pick, kind, yaw, size) = (chance(), chance(), chance() * 360.0 - 180.0, small + (large - small) * chance());
        let inside = |(p, q): &(Vec3, Vec3)| at.x >= p.x.min(q.x) && at.x <= p.x.max(q.x) && at.z >= p.z.min(q.z) && at.z <= p.z.max(q.z);
        if clear.iter().any(inside) || used.iter().any(|u| u.distance_squared(at) < apart * apart) {
            continue;
        }
        if let Some(l) = &land {
            let p = Vec2::new(at.x, at.z);
            if !l.covers(p) || l.normal(p).y < steepest || on.as_ref().is_some_and(|on| !on.contains(&l.layer_at(p))) {
                continue;
            }
            at.y = l.height(p);
        }
        used.push(at);
        let mut one = op.clone();
        one["block"] = json!(blocks[((pick * blocks.len() as f32) as usize).min(blocks.len() - 1)]);
        one["variant"] = json!(op["variant"].as_u64().unwrap_or((kind * kinds_of(op) as f32) as u64 + 1));
        ids.push(scene.add(placed(&one, &json!(at.to_array()), yaw, size, library)?));
    }
    let mut done = json!({ "added": ids.len(), "first_id": ids.first(), "last_id": ids.last() });
    if ids.len() < count {
        done["note"] = json!("there was no room for more. Use a smaller 'apart' or a larger area");
    }
    Ok(done)
}

/// Make, change or remove a cutscene. Lists that are given take the place of the old ones, except those of actors, which are
/// found by their object. Objects can be named instead of numbered.
fn cutscene(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    use crate::cutscene::Cutscene;
    let name = op["name"].as_str().ok_or("'name' of the cutscene is missing")?;
    let at = scene.cutscenes.iter().position(|c| c.name == name);
    if op["delete"] == true {
        scene.cutscenes.remove(at.ok_or(format!("there is no cutscene '{name}'"))?);
        return Ok(json!({ "deleted": name }));
    }
    let mut new = op["cutscene"].as_object().cloned().unwrap_or_default();
    let id = |v: &mut Value| -> Result<u32, String> {
        if let Some(n) = v.as_str() {
            let o = scene.objects.iter().find(|o| o.name == n).ok_or(format!("there is no object with the name '{n}'"))?;
            *v = json!(o.id);
        }
        v.as_u64().and_then(|i| u32::try_from(i).ok()).filter(|i| scene.get(*i).is_some()).ok_or(format!("there is no object {v}"))
    };
    for shot in new.get_mut("camera").and_then(Value::as_array_mut).into_iter().flatten() {
        if !shot["look"].is_null() {
            id(&mut shot["look"])?;
        }
    }
    let old = at.map_or_else(|| Cutscene { name: name.into(), ..Default::default() }, |i| scene.cutscenes[i].clone());
    if let Some(list) = new.get_mut("actors").and_then(Value::as_array_mut) {
        let mut all: Vec<Value> = old.actors.iter().map(|a| json!(a)).collect();
        for actor in list.iter_mut() {
            let id = id(&mut actor["object"])?;
            let tall = scene.get(id).map_or(0.0, |o| o.size[1]);
            for stand in actor.get_mut("path").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
                if let Some(y) = stand.remove("stand_on") {
                    let y = y.as_f64().ok_or("stand_on must be a number")?;
                    let place = stand.get_mut("position").and_then(Value::as_array_mut).filter(|p| p.len() == 3).ok_or("a place in a path needs a 'position' of three numbers")?;
                    place[1] = json!(y as f32 + tall * 0.5);
                }
            }
            let known = all.iter().position(|a| a["object"] == id);
            if actor["delete"] == true {
                known.map(|i| all.remove(i));
            } else if let Some(Value::Object(a)) = known.map(|i| &mut all[i]) {
                merge(a, actor.as_object().ok_or("an actor must be a set of fields")?);
            } else {
                all.push(actor.clone());
            }
        }
        *list = all;
    }
    let Value::Object(mut fields) = json!(old) else { return Err("internal error".into()) };
    merge(&mut fields, &new);
    let mut c: Cutscene = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("cutscene field: {e}"))?;
    c.sort();
    c.check()?;
    let told = json!({ "cutscene": c.name, "seconds": c.seconds, "notes": c.troubles(scene, library) });
    match at {
        Some(i) => scene.cutscenes[i] = c,
        None => scene.cutscenes.push(c),
    }
    Ok(told)
}

/// One change to a scene, as AI tools write it.
pub fn apply(scene: &mut Scene, op: &Value, library: &Library) -> Result<Value, String> {
    let id = |v: &Value| -> Result<u32, String> {
        v["id"].as_u64().and_then(|i| u32::try_from(i).ok()).ok_or_else(|| "a number is needed for 'id'".to_string())
    };
    match op["op"].as_str().unwrap_or("") {
        "add" => {
            let o = patched(&Object::default(), &op["object"], library)?;
            let new = scene.add(o);
            Ok(json!({ "added": new }))
        }
        "update" => {
            let id = id(op)?;
            let old = scene.get(id).ok_or(format!("there is no object with the id {id}"))?;
            let new = patched(old, &op["object"], library)?;
            if let Some(o) = scene.get_mut(id) {
                *o = new;
            }
            Ok(json!({ "updated": id }))
        }
        "place" => {
            let at = spot_of(&op["at"], "at", scene)? + Vec3::Y * op["above"].as_f64().unwrap_or(0.0) as f32;
            let o = placed(op, &json!(at.to_array()), op["yaw"].as_f64().unwrap_or(0.0) as f32, op["scale"].as_f64().unwrap_or(1.0) as f32, library)?;
            let id = scene.add(o);
            if op["snap"] == true {
                crate::snap::change(scene, &json!({ "id": id, "reach": op["reach"], "grid": op["grid"] }))?;
            }
            Ok(json!({ "added": id }))
        }
        "row" => {
            let (from, to) = (place_of(&op["from"], "from")?, place_of(&op["to"], "to")?);
            let first = placed(op, &op["from"], 0.0, op["scale"].as_f64().unwrap_or(1.0) as f32, library)?;
            let step = first.size[0] + op["gap"].as_f64().unwrap_or(0.0) as f32;
            let way = to - from;
            let count = (way.length() / step.max(0.05)).round().max(1.0) as usize;
            if count > MAX_AT_ONCE {
                return Err(format!("this row would need {count} pieces, the most is {MAX_AT_ONCE}"));
            }
            let along = way.normalize_or(Vec3::X);
            // The front of the pieces looks to the right of the way.
            let yaw = (-along.z).atan2(along.x).to_degrees() + op["yaw"].as_f64().unwrap_or(0.0) as f32;
            // Stretched a little, so that the row ends exactly where it should.
            let room = way.length() / count as f32;
            let mut ids = vec![];
            for i in 0..count {
                let mut at = from + way * ((i as f32 + 0.5) / count as f32);
                if let (Some(l), Some(2)) = (&scene.land, op["from"].as_array().map(Vec::len)) {
                    at.y = l.height(Vec2::new(at.x, at.z));
                }
                let mut one = op.clone();
                one["variant"] = json!(op["variant"].as_u64().unwrap_or(i as u64 % kinds_of(op) + 1));
                let mut o = placed(&one, &json!(at.to_array()), yaw, op["scale"].as_f64().unwrap_or(1.0) as f32, library)?;
                if op["gap"].is_null() {
                    o.size[0] *= (room / step).clamp(0.8, 1.25);
                }
                ids.push(scene.add(o));
            }
            Ok(json!({ "added": ids }))
        }
        "scatter" => scatter(scene, op, library),
        "land" => crate::land::apply(scene, op),
        "enemy" => crate::foes::change(scene, op, library),
        "lanes" => crate::lanes::change(scene, op, library),
        "snap" => crate::snap::change(scene, op),
        "match" => crate::lanes::change::change(scene, op, library),
        "weapons" => crate::arms::change(scene, op, library),
        "plan" => crate::plan::change(scene, op, library),
        "delete" => {
            let id = id(op)?;
            let n = scene.objects.len();
            scene.objects.retain(|o| o.id != id);
            if n == scene.objects.len() {
                return Err(format!("there is no object with the id {id}"));
            }
            scene.cutscenes.iter_mut().for_each(|c| c.actors.retain(|a| a.object != id));
            Ok(json!({ "deleted": id }))
        }
        "environment" => {
            let Value::Object(mut fields) = json!(scene.environment) else { return Err("internal error".into()) };
            merge(&mut fields, op["environment"].as_object().ok_or("'environment' must be a set of fields")?);
            scene.environment = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("environment field: {e}"))?;
            scene.environment.check()?;
            Ok(json!({ "environment": "changed" }))
        }
        "scene" => {
            if let Some(name) = op["name"].as_str() {
                scene.name = name.into();
            }
            if !op["spawn"].is_null() {
                scene.spawn = match op["spawn"].as_array().map(Vec::len) {
                    Some(2) => (spot_of(&op["spawn"], "spawn", scene)? + Vec3::Y * 0.05).to_array(),
                    _ => serde_json::from_value(op["spawn"].clone()).map_err(|e| format!("spawn: {e}"))?,
                };
            }
            if let Some(yaw) = op["spawn_yaw"].as_f64() {
                scene.spawn_yaw = yaw as f32;
            }
            if let Some(feet) = op["feet"].as_bool() {
                scene.feet = feet;
            }
            if op["clear"] == true {
                scene.objects.clear();
                (scene.land, scene.load_distance) = (None, 0.0);
                scene.cutscenes.clear();
                scene.scripts.clear();
                scene.menus = Default::default();
                scene.feet = op["feet"].as_bool().unwrap_or(true);
                scene.player = Default::default();
                scene.sound = Default::default();
                (scene.roblox, scene.shooter) = (None, None);
            }
            if !op["player"].is_null() {
                let mut new = op["player"].as_object().ok_or("'player' must be a set of fields")?.clone();
                // Just true or false switches fast movement on and off.
                if let Some(kind) = new.get("kind").and_then(|k| serde_json::from_value(k.clone()).ok()) {
                    scene.player.kind = kind;
                }
                match new.get("agile") {
                    Some(Value::Bool(on)) => {
                        scene.player.quicken(*on);
                        new.remove("agile");
                    }
                    Some(Value::Object(_)) => scene.player.quicken(true),
                    Some(Value::Null) => scene.player.quicken(false),
                    _ => {}
                }
                let Value::Object(mut fields) = json!(scene.player) else { return Err("internal error".into()) };
                merge(&mut fields, &new);
                scene.player = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("player field: {e}"))?;
            }
            if !op["sound"].is_null() {
                let Value::Object(mut fields) = json!(scene.sound) else { return Err("internal error".into()) };
                merge(&mut fields, op["sound"].as_object().ok_or("'sound' must be a set of fields")?);
                scene.sound = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("sound field: {e}"))?;
            }
            if let Some(d) = op["load_distance"].as_f64() {
                scene.load_distance = d as f32;
            }
            if !op["menus"].is_null() {
                let Value::Object(mut fields) = json!(scene.menus) else { return Err("internal error".into()) };
                merge(&mut fields, op["menus"].as_object().ok_or("'menus' must be a set of fields")?);
                scene.menus = serde_json::from_value(Value::Object(fields)).map_err(|e| format!("menus field: {e}"))?;
            }
            if !op["scripts"].is_null() {
                scene.scripts = serde_json::from_value(op["scripts"].clone()).map_err(|e| format!("scripts: {e}"))?;
            }
            match &op["roblox"] {
                Value::Null if op.get("roblox").is_none() => {}
                Value::Null | Value::Bool(false) => scene.roblox = None,
                Value::Bool(true) => scene.roblox = Some(scene.roblox.take().unwrap_or_default()),
                Value::Object(change) => {
                    let Value::Object(mut fields) = json!(scene.roblox.as_deref().cloned().unwrap_or_default()) else { return Err("internal error".into()) };
                    merge(&mut fields, change);
                    scene.roblox = Some(serde_json::from_value(Value::Object(fields)).map_err(|e| format!("roblox field: {e}"))?);
                }
                _ => return Err("'roblox' must be a set of fields, true, or null for a game that isn't for Roblox".into()),
            }
            match &op["shooter"] {
                Value::Null if op.get("shooter").is_none() => {}
                Value::Null | Value::Bool(false) => scene.shooter = None,
                Value::Bool(true) => scene.shooter = Some(scene.shooter.take().unwrap_or_default()),
                Value::Object(change) => {
                    let Value::Object(mut fields) = json!(scene.shooter.as_deref().cloned().unwrap_or_default()) else { return Err("internal error".into()) };
                    merge(&mut fields, change);
                    scene.shooter = Some(serde_json::from_value(Value::Object(fields)).map_err(|e| format!("shooter field: {e}"))?);
                }
                _ => return Err("'shooter' must be a set of fields, true, or null for a game that isn't a tactical shooter".into()),
            }
            Ok(json!({ "scene": scene.name }))
        }
        "cutscene" => cutscene(scene, op, library),
        other => Err(format!("unknown op '{other}'. Use add, place, row, scatter, land, plan, enemy, update, delete, environment, scene or cutscene")),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An empty project of its own for a test.
    pub fn project(name: &str) -> Doc {
        doc(name)
    }

    fn doc(name: &str) -> Doc {
        let root = std::env::temp_dir().join(format!("railshot-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Doc::open(&root, None).unwrap()
    }

    #[test]
    fn drawn_characters_keep_their_brightness() {
        let mut d = doc("bright");
        d.make_character("flat", &json!({ "look": "2d" }), None).unwrap();
        let op = json!({"op": "place", "block": "character/flat", "at": [0, 0, 0], "object": {"glow": 1.35}});
        d.edit(|s, l| apply(s, &op, l)).unwrap();
        let o = d.scene.objects.last().unwrap().clone();
        assert!((o.position[1] - o.size[1] * 0.5).abs() < 0.001, "it stands on the ground");
        let items = d.items(&[o], &Default::default(), &Default::default(), &mut vec![]);
        assert_eq!(items[0].glow, 1.35);
        let _ = std::fs::remove_dir_all(&d.root);
    }

    #[test]
    fn a_failed_batch_changes_nothing() {
        let mut d = doc("batch");
        let before = d.scene.clone();
        let ops = [json!({"op": "add", "object": {"name": "Ok"}}), json!({"op": "delete", "id": 9999})];
        let r = d.edit(|s, l| ops.iter().map(|o| apply(s, o, l)).collect::<Result<Vec<_>, _>>());
        assert!(r.is_err() && d.scene == before && !d.can_undo());
        let _ = std::fs::remove_dir_all(&d.root);
    }

    #[test]
    fn add_update_undo_and_save() {
        let mut d = doc("undo");
        let op = json!({"op": "add", "object": {"name": "Lamp", "size": [1, 2, 1], "stand_on": 0, "light": {"element": "void"}}});
        let id = d.edit(|s, l| apply(s, &op, l)).unwrap()["added"].as_u64().unwrap() as u32;
        assert_eq!(d.scene.get(id).unwrap().position[1], 1.0);
        let op = json!({"op": "update", "id": id, "object": {"light": {"intensity": 5}}});
        d.edit(|s, l| apply(s, &op, l)).unwrap();
        let light = d.scene.get(id).unwrap().light.clone().unwrap();
        assert_eq!((light.intensity, light.element.as_deref()), (5.0, Some("void")));
        assert!(d.edit(|s, l| apply(s, &json!({"op": "update", "id": id, "object": {"colour": 1}}), l)).is_err(), "unknown fields must be refused");
        assert!(d.unsaved() && d.undo() && d.undo() && !d.undo() && !d.unsaved());
        assert!(d.redo() && d.scene.get(id).is_some());
        assert!(d.save(Some("../out")).is_err());
        d.save(Some("copy")).unwrap();
        assert_eq!(d.scenes(), ["copy", START_SCENE]);
        // Two tests with the same scene open.
        let mut other = Doc::open(&d.root, Some("copy")).unwrap();
        other.scene.name = "Other".into();
        other.save(None).unwrap();
        other.save(None).unwrap();
        d.scene.name = "Mine".into();
        assert!(d.save(None).is_err() && d.unsaved(), "the work of the other test must not vanish");
        d.save(None).unwrap();
        let _ = std::fs::remove_dir_all(&d.root);
    }

    #[test]
    fn cutscenes_are_made_changed_and_removed() {
        let mut d = doc("films");
        let id = d.scene.objects.iter().find(|o| !o.locked).unwrap().id;
        let name = d.scene.get(id).unwrap().name.clone();
        let mut change = |op: Value| d.edit(|s, l| apply(s, &op, l)).map(|r| (r, d.scene.cutscenes.clone()));
        let op = json!({"op": "cutscene", "name": "intro", "cutscene": {"seconds": 5, "camera": [{"at": 3, "eye": [0, 1, 2]}, {"at": 0, "eye": [0, 1, 5], "look": name}],
            "actors": [{"object": name, "path": [{"at": 1, "position": [1, 9, 2], "stand_on": 0}], "animations": [{"at": 0, "name": "Wave"}]}], "events": [{"at": 9, "send": "late"}]}});
        let (told, all) = change(op).unwrap();
        assert_eq!(told["notes"].as_array().unwrap().len(), 2, "it has no animations, and something comes too late: {told}");
        assert!(all[0].camera[0].look == Some(id) && all[0].camera[1].at == 3.0 && all[0].actors[0].object == id && all[0].bars);
        assert!(all[0].actors[0].path[0].position[1] < 5.0, "it stands on the ground");
        // Only what is given changes, also within an actor.
        let (_, all) = change(json!({"op": "cutscene", "name": "intro", "cutscene": {"bars": false, "actors": [{"object": id, "animations": []}]}})).unwrap();
        assert!(!all[0].bars && all[0].seconds == 5.0 && all[0].actors[0].path.len() == 1 && all[0].actors[0].animations.is_empty());
        for wrong in [json!({"camera": [{"at": 1, "place": 3}]}), json!({"actors": [{"object": "Nobody"}]}), json!({"seconds": -2})] {
            assert!(change(json!({"op": "cutscene", "name": "intro", "cutscene": wrong})).is_err());
        }
        let (_, all) = change(json!({"op": "delete", "id": id})).unwrap();
        assert!(all[0].actors.is_empty());
        assert!(change(json!({"op": "cutscene", "name": "intro", "delete": true})).unwrap().1.is_empty());
        // The example in the guide is a real one.
        let guide = crate::cutscene::GUIDE;
        let text = &guide[guide.find("{\"op\"").unwrap()..guide.find("\nAll times").unwrap()];
        let mut op: Value = serde_json::from_str(text).unwrap();
        op["cutscene"]["actors"][0]["object"] = json!(d.scene.objects[0].id);
        op["cutscene"]["camera"].as_array_mut().unwrap().iter_mut().for_each(|s| s["look"] = Value::Null);
        d.edit(|s, l| apply(s, &op, l)).unwrap();
        let _ = std::fs::remove_dir_all(&d.root);
    }

    #[test]
    fn finds_the_room() {
        let d = doc("room");
        assert_eq!(d.room(), (Vec3::new(-7.0, 0.0, -8.0), Vec3::new(7.0, 5.0, 8.0)));
        let _ = std::fs::remove_dir_all(&d.root);
    }
}

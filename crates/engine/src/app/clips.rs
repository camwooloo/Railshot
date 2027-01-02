//! Writing down orders for clips of what AI tools change, and filming them in the helper that has no window.

use super::*;
use crate::clips::{self, Order, RATE, SIZE, video::Video, words::{self, Over}};
use crate::cutscene::Cutscene;
use crate::render::Image;
use crate::scene::Scene;
use railshot_front::clips as done;
use railshot_front::pc::Settings;
use std::path::PathBuf;

/// Clouds, fire and water have been going on for a while when a clip begins.
const WARM: f32 = 20.0;
/// How often is looked whether the person needs the PC, in frames.
const LOOK_EVERY: u32 = 10;
/// How long a clip that has begun waits for the person.
const PATIENCE: Duration = Duration::from_secs(20 * 60);
/// How long an AI tool waits for a clip that it has asked for.
const LONGEST_CLIP: Duration = Duration::from_secs(380);

impl Engine {
    /// After an AI tool has saved: the change since the last time it was saved becomes a clip. Costs the running game nothing but writing it down.
    pub(super) fn clip_of_save(&mut self, before: Option<Scene>, args: &Value) -> Option<Value> {
        self.saved_before = Some((self.doc.file.clone(), before.clone()));
        if !Settings::load().clips {
            return None;
        }
        let after = &self.doc.scene;
        if before.as_ref().is_some_and(|b| !clips::compare(b, after, &Default::default()).any()) || after.objects.is_empty() && after.land.is_none() {
            return None;
        }
        let o = self.clip_order(args["what_is_new"].as_str());
        match clips::order(&self.doc.root, o, before.as_ref(), after) {
            Ok(f) => Some(json!({ "will_be": f.join(done::VIDEO).display().to_string(), "note": "A short clip of this change is filmed in the background for the person, a minute or two after the last save and not while they play. Nothing to do or to wait for" })),
            Err(e) => {
                eprintln!("no clip: {e}");
                None
            }
        }
    }

    fn clip_order(&self, title: Option<&str>) -> Order {
        let eye = self.editor.eye;
        let to = eye + self.editor.view().rot * Vec3::NEG_Z * 8.0;
        Order {
            title: title.unwrap_or("").trim().chars().take(120).collect(),
            scene: self.doc.file.clone(),
            by: self.run.as_ref().map(|r| r.entry.by.clone()).unwrap_or_default(),
            view: Some((eye.to_array(), to.to_array())),
            ..Default::default()
        }
    }

    /// An AI tool has made or changed a character: they get a clip of their own. `old` are their settings before, if they were there.
    pub(super) fn clip_of_character(&mut self, name: &str, old: Option<String>) {
        let full = format!("{0}{1}", crate::character::PREFIX, name.strip_prefix(crate::character::PREFIX).unwrap_or(name));
        let new = crate::character::text(&self.doc.models(), &full).ok();
        if !Settings::load().clips || new == old {
            return;
        }
        let Some(size) = self.doc.library.find(&full).map(|i| self.doc.library.models[i].1.size) else { return };
        let stage = clips::stage(&full, size);
        let who = &stage.name;
        let o = Order {
            title: if old.is_some() { format!("{who} has changed") } else { format!("New: {who}") },
            people: [(full.clone(), old.clone())].into(),
            scene: full.replace('/', "-"),
            view: None,
            ..self.clip_order(None)
        };
        if let Err(e) = clips::order(&self.doc.root, o, old.is_some().then_some(&stage), &stage) {
            eprintln!("no clip: {e}");
        }
    }

    /// `make_clip` of AI tools. It answers when the clip is there, while the engine goes on.
    pub(super) fn make_clip(&mut self, r: Request) {
        match self.ask_for_clip(&r.args) {
            Ok(folder) => drop(std::thread::spawn(move || r.reply.send(wait_for(&folder)))),
            Err(e) => drop(r.reply.send(Err(e))),
        }
    }

    fn ask_for_clip(&mut self, args: &Value) -> Result<PathBuf, String> {
        self.doc.commit();
        let point = |k: &str| -> Result<Option<[f32; 3]>, String> {
            if args[k].is_null() {
                return Ok(None);
            }
            let p: [f32; 3] = serde_json::from_value(args[k].clone()).map_err(|_| format!("'{k}' must be three numbers"))?;
            p.iter().all(|v| v.is_finite() && v.abs() <= 10_000.0).then_some(Some(p)).ok_or(format!("'{k}' is out of range"))
        };
        let mut o = Order { now: true, play: clips::moves(&args["play"])?, ..self.clip_order(args["title"].as_str()) };
        o.camera = match (point("eye")?, point("target")?) {
            (Some(e), Some(t)) => Some((e, t)),
            (None, None) => None,
            _ => return Err("'eye' and 'target' belong together".into()),
        };
        if !args["object"].is_null() {
            let id = args["object"].as_u64().and_then(|v| u32::try_from(v).ok()).filter(|i| self.doc.scene.get(*i).is_some());
            o.object = Some(id.ok_or("there is no such object")?);
        }
        if let Some(name) = args["cutscene"].as_str() {
            if !self.doc.scene.cutscenes.iter().any(|c| c.name == name) {
                return Err(format!("there is no cutscene '{name}' in this scene"));
            }
            o.cutscene = Some(name.into());
        }
        let alone = !o.play.is_empty() || o.cutscene.is_some() || args["before"] == false;
        let before = if alone {
            None
        } else if self.doc.unsaved() {
            self.doc.saved().cloned()
        } else {
            self.saved_before.as_ref().filter(|(f, _)| *f == self.doc.file).and_then(|(_, b)| b.clone())
        };
        // Nothing has changed: then it is a clip of how it is.
        let before = before.filter(|b| clips::compare(b, &self.doc.scene, &Default::default()).any());
        clips::order(&self.doc.root, o, before.as_ref(), &self.doc.scene)
    }

    /// The helper's whole life: film what is waiting, and close.
    pub(super) fn film_clips(&mut self, el: &ActiveEventLoop) {
        let root = self.doc.root.clone();
        loop {
            let stop = || self.run.as_ref().is_some_and(Run::told_to_stop);
            if !clips::wait(&root, stop) {
                return;
            }
            let Some((folder, mut o)) = clips::next(&root) else { continue };
            o.tries += 1;
            // One that has ended this program twice would do so for ever.
            let made = if o.tries > 2 { Err("it could not be filmed".into()) } else { runs::write(&folder.join(clips::ORDER), &o).and_then(|()| self.film_clip(el, &folder, &o)) };
            self.play = None;
            (self.film, self.film_time, self.still) = (None, None, None);
            match made {
                // More was saved while it was filmed, so it is filmed once more with that.
                Ok(()) if clips::newer(&folder, &o) => {}
                Ok(()) => {
                    clips::finish(&folder);
                    done::tidy(&root, Settings::load().clips_space);
                }
                Err(e) => {
                    eprintln!("{}: {e}", folder.display());
                    let _ = if o.now { std::fs::write(folder.join(clips::PROBLEM), e) } else { std::fs::remove_dir_all(&folder) };
                }
            }
        }
    }

    fn film_clip(&mut self, el: &ActiveEventLoop, folder: &Path, o: &Order) -> Result<(), String> {
        let (before, after) = clips::scenes(folder, o)?;
        let c = before.as_ref().map(|b| clips::compare(b, &after, &o.people)).unwrap_or_default();
        let title = if o.title.is_empty() { clips::title(before.as_ref(), &after, &c) } else { o.title.clone() };
        let mut reel = Reel::new(folder, &title, before.is_some())?;
        if !o.play.is_empty() {
            self.film_play(el, o, &after, &mut reel)?;
        } else if let Some(name) = &o.cutscene {
            let cut = after.cutscenes.iter().find(|c| c.name == *name).cloned().ok_or("the cutscene is gone")?;
            let long = cut.seconds.min(30.0);
            self.film_scene(el, o, &after, &cut, (0.0, long), &mut |_, i| reel.add(i, None))?;
        } else {
            let long = if before.is_some() { clips::LONG } else { clips::LONG_NEW };
            // The newest models first, because the camera goes by them.
            self.dress(o, false)?;
            self.doc.take_scene(after.clone(), "clip")?;
            let mut world = crate::world::World::new(&self.doc.scene, self.doc.library.clone());
            world.physics.step();
            let cut = clips::camera(o, before.as_ref(), &self.doc.scene, &self.doc.library, &world, long);
            drop(world);
            let (from, to) = clips::WIPE;
            let mut old = VecDeque::new();
            if let Some(b) = &before {
                self.dress(o, true)?;
                self.film_scene(el, o, b, &cut, (0.0, to), &mut |t, i| {
                    if t < from { reel.add(i, Some(false)) } else { old.push_back(i); Ok(()) }
                })?;
                self.dress(o, false)?;
            }
            let begin = if before.is_some() { from } else { 0.0 };
            self.film_scene(el, o, &after, &cut, (begin, long), &mut |t, new| match old.pop_front() {
                Some(mut i) => {
                    clips::wipe(&mut i.rgba, &new.rgba, new.width as usize, (t - from) / (to - from));
                    reel.add(i, None)
                }
                None => reel.add(new, before.is_some().then_some(true)),
            })?;
        }
        let about = done::About {
            title, scene: if o.people.is_empty() { o.scene.clone() } else { String::new() }, scene_name: after.name.clone(), by: o.by.clone(), made: runs::clock(), seen: false, before: before.is_some(), ..Default::default()
        };
        reel.finish(about)
    }

    /// Give the characters of this order their old or their new looks.
    fn dress(&mut self, o: &Order, old: bool) -> Result<(), String> {
        for (full, text) in &o.people {
            let model = match text.as_ref().filter(|_| old) {
                Some(t) => crate::character::Character::read(t)?.make_in(&self.doc.root)?,
                None => crate::character::load(&self.doc.models(), full)?,
            };
            self.doc.show_character(full, model);
        }
        Ok(())
    }

    /// A scene from a moment to another, along the camera of a cutscene.
    fn film_scene(&mut self, el: &ActiveEventLoop, o: &Order, scene: &Scene, cut: &Cutscene, (from, to): (f32, f32), take: &mut dyn FnMut(f32, Image) -> Result<(), String>) -> Result<(), String> {
        let mut scene = scene.clone();
        for o in scene.objects.iter_mut().filter(|x| x.model.as_ref().is_some_and(|m| o.people.contains_key(m))) {
            // They may have grown.
            if let Some(i) = self.doc.library.find(o.model.as_deref().unwrap_or("")) {
                o.size = self.doc.library.models[i].1.size.into();
                o.position[1] = o.size[1] * 0.5;
            }
        }
        self.doc.take_scene(scene.clone(), "clip")?;
        scene.cutscenes.retain(|c| c.name != cut.name);
        scene.cutscenes.push(cut.clone());
        let mut film = Preview::new(&scene, self.doc.library.clone(), &cut.name).ok_or("the camera is missing")?;
        film.seek(from);
        (self.film, self.film_time) = (Some(film), Some(WARM + from));
        self.ready_to_film(el)?;
        let (first, last) = ((from * RATE as f32).round() as u32, (to * RATE as f32).round() as u32);
        for n in first..last {
            let t = n as f32 / RATE as f32;
            if n > first && let Some(f) = &mut self.film {
                f.play(1.0 / RATE as f32);
            }
            self.film_time = Some(WARM + t);
            let mut image = self.film_frame(el, o, n, false)?;
            if let Some(f) = self.film.as_ref().filter(|_| cut.name != clips::CAMERA) {
                f.run.overlay().stain(&mut image);
            }
            take(t, image)?;
        }
        Ok(())
    }

    /// The game itself, played by these steps, with its displays.
    fn film_play(&mut self, el: &ActiveEventLoop, o: &Order, scene: &Scene, reel: &mut Reel) -> Result<(), String> {
        self.doc.take_scene(scene.clone(), "clip")?;
        self.start_play(&crate::save::Way::default());
        self.still = Some(0.0);
        self.ready_to_film(el)?;
        let dt = 1.0 / RATE as f32;
        let mut n = 0;
        for m in &o.play {
            if let Some(id) = &m.press {
                crate::menu::tools::answer(&mut self.doc, self.play.as_mut(), "press_menu", &json!({ "id": id }))?;
            }
            let Some(p) = &mut self.play else { return Err("the game has ended".into()) };
            if let Some(code) = &m.code {
                p.run(code)?;
            }
            let look = |p: &Play, yaw: Option<f32>, pitch: Option<f32>, by: (f32, f32)| {
                let p = &mut p.game_mut().player;
                p.turn(yaw.map_or(p.yaw, f32::to_radians) + by.0.to_radians(), pitch.map_or(p.pitch, f32::to_radians) + by.1.to_radians());
            };
            look(p, m.yaw, m.pitch, (0.0, 0.0));
            let press = |p: &Play, down: bool| m.keys.iter().for_each(|k| p.game_mut().world.input.press(&k.to_lowercase(), down));
            press(p, true);
            let walk = Vec2::new(m.right, m.forward).clamp_length_max(1.0);
            for i in 0..(m.seconds * RATE as f32).round() as u32 {
                let held = if m.keys.is_empty() { Input::default() } else { self.moves(0.0) };
                let input = Input { walk, run: m.run, jump: (m.jump || held.jump) && i == 0, dash: held.dash && i == 0, crouch: held.crouch, hold: m.jump || held.hold, ..Default::default() };
                if let Some(p) = &self.play {
                    look(p, None, None, (m.turn * dt, m.tilt * dt));
                }
                self.still = Some(self.still.unwrap_or(0.0) + dt as f64);
                self.advance(Instant::now(), dt, input, el)?;
                self.last_hud = None;
                let image = self.film_frame(el, o, n, true)?;
                reel.add(image, None)?;
                n += 1;
            }
            if let Some(p) = &self.play {
                press(p, false);
            }
        }
        Ok(())
    }

    /// The light of this scene has to be there from the first picture on.
    fn ready_to_film(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let turn = self.need_turn()?;
        self.need_card()?;
        let soft = self.renderer.as_ref().is_some_and(|r| ["llvmpipe", "lavapipe", "basic render"].iter().any(|n| r.adapter_name.to_lowercase().contains(n)));
        for i in 0..3 {
            if let Some(r) = self.renderer.as_mut() {
                // Without a graphics card bounced light would take minutes.
                r.in_passing = soft;
                if i == 0 {
                    r.hurry();
                }
            }
            self.frame(true, el)?;
        }
        drop(turn);
        Ok(())
    }

    fn film_frame(&mut self, el: &ActiveEventLoop, o: &Order, n: u32, with_ui: bool) -> Result<Image, String> {
        self.last_asked = Instant::now();
        if n % LOOK_EVERY == 0 {
            let began = Instant::now();
            loop {
                if self.run.as_ref().is_some_and(Run::told_to_stop) {
                    self.quit = true;
                    return Err("stopped by the person at the computer".into());
                }
                if o.now || clips::free() {
                    break;
                }
                if began.elapsed() > PATIENCE {
                    return Err("the PC was needed for something else all this time".into());
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        let began = Instant::now();
        let turn = self.need_turn()?;
        self.need_card()?;
        self.frame(true, el)?;
        let image = self.renderer.as_mut().ok_or("the graphics card is not ready")?.screenshot(with_ui)?;
        drop(turn);
        if self.in_use {
            std::thread::sleep((began.elapsed() * 3).min(Duration::from_secs(2)));
        }
        Ok(image)
    }
}

/// The files of a clip while it is made.
struct Reel {
    folder: PathBuf,
    video: Result<Video, String>,
    frames: u32,
    small: u32,
    title: Over,
    /// The words before and after, large and small.
    large: Option<[Over; 2]>,
    little: Option<[Over; 2]>,
}

impl Reel {
    fn new(folder: &Path, title: &str, both: bool) -> Result<Self, String> {
        let pair = |size| both.then(|| [words::BEFORE, words::AFTER].map(|w| Over::new(size, "", Some(w))));
        Ok(Self {
            folder: folder.into(),
            video: Video::new(&folder.join(done::VIDEO), SIZE, RATE),
            frames: 0,
            small: 0,
            title: Over::new(SIZE, title, None),
            large: pair(SIZE),
            little: pair(done::SIZE),
        })
    }

    /// `after` says which word stands in the corner.
    fn add(&mut self, image: Image, after: Option<bool>) -> Result<(), String> {
        let whole = image::RgbaImage::from_raw(image.width, image.height, image.rgba).ok_or("there is no picture")?;
        let sized = |to: (u32, u32)| {
            let i = if whole.dimensions() == to { whole.clone() } else { image::imageops::resize(&whole, to.0, to.1, image::imageops::FilterType::Triangle) };
            Image { width: to.0, height: to.1, rgba: i.into_raw() }
        };
        let word = |all: &Option<[Over; 2]>, on: &mut Image| {
            if let (Some(w), Some(a)) = (all, after) {
                w[a as usize].put(on, 1.0);
            }
        };
        if self.small * RATE <= self.frames * done::RATE {
            let mut i = sized(done::SIZE);
            word(&self.little, &mut i);
            let rgb: Vec<u8> = i.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            let mut out = vec![];
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(&rgb, i.width, i.height, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
            std::fs::write(done::picture(&self.folder, self.small), out).map_err(|e| e.to_string())?;
            self.small += 1;
        }
        if let Ok(v) = &mut self.video {
            let mut i = sized(SIZE);
            word(&self.large, &mut i);
            self.title.put(&mut i, self.frames as f32 / RATE as f32 / 0.5);
            if let Err(e) = v.add(&i) {
                self.video = Err(e);
            }
        }
        self.frames += 1;
        Ok(())
    }

    fn finish(self, about: done::About) -> Result<(), String> {
        let file = self.folder.join(done::VIDEO);
        let video = match self.video.and_then(Video::finish) {
            Ok(()) => Some(file),
            // The small pictures are enough for the program itself.
            Err(e) => {
                eprintln!("{e}");
                let _ = std::fs::remove_file(file);
                None
            }
        };
        if self.small == 0 {
            return Err("there is nothing to see".into());
        }
        let about = done::About { frames: self.small, seconds: self.frames as f32 / RATE as f32, ..about };
        done::Clip { folder: self.folder, about, video }.write()
    }
}

/// For the AI tool: where the clip is, and some moments of it in one picture.
fn wait_for(folder: &Path) -> Result<Value, String> {
    let began = Instant::now();
    while began.elapsed() < LONGEST_CLIP {
        if let Ok(e) = std::fs::read_to_string(folder.join(clips::PROBLEM)) {
            let _ = std::fs::remove_dir_all(folder);
            return Err(format!("the clip could not be made: {e}"));
        }
        if let Some(c) = done::open(folder) {
            let some: Vec<Image> = (0..6).filter_map(|i| {
                let p = image::load_from_memory(&c.frame((c.about.frames - 1) * i / 5)?).ok()?.to_rgba8();
                Some(Image { width: p.width(), height: p.height(), rgba: p.into_raw() })
            }).collect();
            let sheet = Image::sheet(&some, 3);
            let png = base64::prelude::BASE64_STANDARD.encode(sheet.png()?);
            return Ok(json!({ "title": c.about.title, "seconds": c.about.seconds, "video": c.video.as_ref().map(|v| v.display().to_string()), "pictures": c.folder.display().to_string(),
                "begins_with_before": c.about.before, "note": "The picture shows six moments of it. Give the person the path of the video", "width": sheet.width, "height": sheet.height, "png": png }));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("the clip is not ready yet, as the PC is busy. It will be in {}", folder.display()))
}

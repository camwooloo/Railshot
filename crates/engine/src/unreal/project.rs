//! Brings in an Unreal project with the person's own Unreal Editor, which runs `export.py` without a window.
//! What it writes down is then read here, and made into the same things as a packaged game.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use image::RgbaImage;
use railshot_unreal::level::{Lamp, LampKind, Level, Spot, Thing, strength, warmth};
use railshot_unreal::material::{Channel, Look, Material, look};
use railshot_unreal::project::Place;
use serde::Deserialize;

use super::code;
use super::make::{Painted, Solid, Source, called, make};
use super::{Made, Order, Progress, STOPPED};

const SCRIPT: &str = include_str!("export.py");

#[derive(Deserialize, Default)]
#[serde(default)]
struct Written {
    unreal: String,
    game: String,
    failed: Option<String>,
    levels: Vec<WLevel>,
    meshes: HashMap<String, WMesh>,
    materials: HashMap<String, WMaterial>,
    pictures: HashMap<String, WPicture>,
    sounds: BTreeMap<String, String>,
    movements: Vec<WMovement>,
    blueprints: BTreeMap<String, String>,
    troubles: Vec<String>,
}

#[derive(Deserialize)]
struct WSpot {
    at: [f64; 3],
    turn: [f64; 4],
    scale: [f64; 3],
}

impl From<WSpot> for Spot {
    fn from(s: WSpot) -> Self {
        Spot { at: s.at, turn: s.turn, scale: s.scale }
    }
}

#[derive(Deserialize)]
struct WLevel {
    name: String,
    things: Vec<WThing>,
    lamps: Vec<WLamp>,
    start: Option<WSpot>,
    left: BTreeMap<String, usize>,
    troubles: Vec<String>,
}

#[derive(Deserialize)]
struct WThing {
    name: String,
    class: String,
    mesh: String,
    bones: bool,
    materials: Vec<Option<String>>,
    spot: WSpot,
    solid: bool,
    visible: bool,
    falls: bool,
}

#[derive(Deserialize)]
struct WLamp {
    name: String,
    kind: String,
    spot: WSpot,
    color: [f64; 3],
    warmth: Option<f64>,
    intensity: f64,
    unit: String,
    reach: f64,
    angle: f64,
    shadows: bool,
}

#[derive(Deserialize)]
struct WMesh {
    file: String,
    bones: bool,
    slots: Vec<WSlot>,
}

#[derive(Deserialize)]
struct WSlot {
    name: String,
    material: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
struct Wire {
    picture: Option<String>,
    setting: Option<String>,
    channel: Option<usize>,
    color: Option<[f64; 4]>,
    number: Option<f64>,
}

#[derive(Deserialize)]
struct WMaterial {
    name: String,
    numbers: BTreeMap<String, f64>,
    colors: BTreeMap<String, [f64; 4]>,
    pictures: BTreeMap<String, String>,
    others: Vec<String>,
    wired: HashMap<String, Wire>,
    blend: String,
    both: bool,
    cut: f64,
    unlit: bool,
}

#[derive(Deserialize)]
struct WPicture {
    file: String,
    kind: String,
    srgb: bool,
    green_up: bool,
}

#[derive(Deserialize)]
struct WMovement {
    name: String,
    mesh: String,
    file: String,
}

/// Paths without the slash in front, as in a packaged game.
fn at(path: &str) -> Place {
    Place { path: path.trim_start_matches('/').into(), at: 0 }
}

struct Exported {
    folder: PathBuf,
    all: Written,
}

/// Files may only come from the folder that was written, whatever stands in the list.
fn inside(folder: &Path, file: &str) -> Result<PathBuf, String> {
    let plain = Path::new(file).components().all(|c| matches!(c, std::path::Component::Normal(_)));
    plain.then(|| folder.join(file)).ok_or_else(|| format!("{file} is not a file of this project"))
}

impl Exported {
    fn open(folder: &Path) -> Result<Self, String> {
        let text = std::fs::read(folder.join("project.json")).map_err(|e| format!("what Unreal has written can't be read: {e}"))?;
        let mut all: Written = serde_json::from_slice(&text).map_err(|e| format!("what Unreal has written can't be read: {e}"))?;
        let short = |k: String| at(&k).path;
        all.meshes = all.meshes.into_iter().map(|(k, v)| (short(k), v)).collect();
        all.materials = all.materials.into_iter().map(|(k, v)| (short(k), v)).collect();
        all.pictures = all.pictures.into_iter().map(|(k, v)| (short(k), v)).collect();
        Ok(Self { folder: folder.into(), all })
    }
}

impl Source for Exported {
    fn shape(&mut self, mesh: &Place, _: bool) -> Result<Solid, String> {
        let m = self.all.meshes.get(&mesh.path).ok_or("Unreal could not write it")?;
        let (mut pieces, recipes, raw) = crate::import::parts(&inside(&self.folder, &m.file)?)?;
        // The file calls its materials by their names, and doesn't always keep their order.
        let slot = |i: usize| -> usize {
            let name = recipes.get(i).map_or("", |r| r.name.as_str());
            let name = name.split("_ncl1_").next().unwrap_or(name);
            let is = |s: &WSlot| s.material.as_deref().map(called).as_deref() == Some(name);
            m.slots.iter().position(is).or_else(|| m.slots.iter().position(|s| s.name == name)).unwrap_or(i)
        };
        for p in &mut pieces {
            p.material = slot(p.material);
        }
        Ok(Solid { pieces, slots: m.slots.iter().map(|s| s.material.as_deref().map(at)).collect(), raw })
    }

    fn look(&mut self, material: &Place) -> Result<Painted, String> {
        let m = self.all.materials.get(&material.path).ok_or("Unreal could not read it")?;
        // Unreal's own names for these, in the writing that the reader of packaged games has too.
        let blend = match m.blend.as_str() {
            "BLEND_MASKED" => "BLEND_Masked",
            "BLEND_OPAQUE" | "" => "BLEND_Opaque",
            b if b.contains("TRANS") => "BLEND_Translucent",
            "BLEND_ADDITIVE" => "BLEND_Additive",
            "BLEND_MODULATE" => "BLEND_Modulate",
            "BLEND_ALPHA_COMPOSITE" => "BLEND_AlphaComposite",
            _ => "BLEND_Opaque",
        };
        let told = Material {
            name: m.name.clone(),
            numbers: m.numbers.clone().into_iter().collect(),
            colors: m.colors.clone().into_iter().collect(),
            pictures: m.pictures.iter().map(|(n, p)| (n.clone(), at(p))).collect(),
            others: m.others.iter().map(|p| at(p)).collect(),
            blend: blend.into(),
            both_sides: m.both,
            cut: m.cut,
            unlit: m.unlit,
        };
        let mut l = look(&told, |p| self.all.pictures.get(&p.path).map(|p| (p.kind.clone(), p.srgb)));
        follow(&mut l, m);
        Ok((m.name.clone(), l, m.both))
    }

    fn picture(&self, at: &Place, most: u32) -> Result<RgbaImage, String> {
        let p = self.all.pictures.get(&at.path).ok_or("Unreal could not write it")?;
        let mut i = image::open(inside(&self.folder, &p.file)?).map_err(|e| e.to_string())?;
        if i.width().max(i.height()) > most {
            i = i.resize(most, most, image::imageops::FilterType::Triangle);
        }
        let mut i = i.into_rgba8();
        if p.green_up {
            i.pixels_mut().for_each(|d| d.0[1] = 255 - d.0[1]);
        }
        Ok(i)
    }
}

/// The wires of a material say more than any name, so what they lead to counts first.
fn follow(l: &mut Look, m: &WMaterial) {
    let wire = |name: &str| m.wired.get(name);
    let picture = |w: &Wire| -> Option<Place> {
        // An instance may have another picture for the same setting.
        w.setting.as_ref().and_then(|s| m.pictures.get(s)).or(w.picture.as_ref()).map(|p| at(p))
    };
    let number = |w: &Wire| w.setting.as_ref().and_then(|s| m.numbers.get(s).copied()).or(w.number);
    let color = |w: &Wire| w.setting.as_ref().and_then(|s| m.colors.get(s).copied()).or(w.color).map(|c| [c[0], c[1], c[2]]);
    if let Some(w) = wire("color") {
        if let Some(p) = picture(w).filter(|_| w.picture.is_some()) {
            l.color_picture = Some(p);
        } else if let Some(c) = color(w).or(number(w).map(|n| [n; 3])) {
            (l.color, l.color_picture) = (Some(c), None);
        }
    }
    if let Some(p) = wire("bumps").filter(|w| w.picture.is_some()).and_then(picture) {
        l.bumps = Some(p);
    }
    let channel = |name: &str, old: &mut Option<Channel>, plain: &mut Option<f64>| {
        let Some(w) = wire(name) else { return };
        if let Some(p) = picture(w).filter(|_| w.picture.is_some()) {
            // Older versions of Unreal don't tell the channel. Then the name of the picture has to.
            let known = old.as_ref().filter(|o| o.picture == p).map(|o| (o.channel, o.less));
            let (channel, less) = w.channel.map(|c| (c, false)).or(known).unwrap_or((0, false));
            *old = Some(Channel { picture: p, channel, less });
        } else if let Some(n) = number(w) {
            (*old, *plain) = (None, Some(n));
        }
    };
    channel("rough", &mut l.rough_picture, &mut l.rough);
    channel("metal", &mut l.metal_picture, &mut l.metal);
    channel("shade", &mut l.shade, &mut None);
    if l.cut.is_some() || l.see_through {
        channel(if l.cut.is_some() { "mask" } else { "opacity" }, &mut l.opacity, &mut None);
    }
    if let Some(w) = wire("glow") {
        if let Some(p) = picture(w).filter(|_| w.picture.is_some()) {
            l.glow_picture = Some(p);
            if l.glow == [0.0; 3] {
                l.glow = [1.0; 3];
            }
        } else if let Some(c) = color(w).or(number(w).map(|n| [n; 3])).filter(|_| l.glow_picture.is_none()) {
            if l.glow == [0.0; 3] {
                l.glow = c.map(|v| v.clamp(0.0, 1000.0));
            }
        }
    }
}

fn level(l: WLevel) -> (String, Level) {
    let lamp = |l: WLamp| {
        let kind = match l.kind.as_str() {
            "sun" => LampKind::Sun,
            "spot" => LampKind::Spot,
            "panel" => LampKind::Panel,
            _ => LampKind::Point,
        };
        let unit = match l.unit.as_str() {
            "CANDELAS" => "Candelas",
            "LUMENS" => "Lumens",
            "EV" => "EV",
            _ => "",
        };
        let warm = l.warmth.map_or([1.0; 3], warmth);
        let angle = l.angle.clamp(1.0, 89.0);
        Lamp {
            name: l.name,
            kind,
            spot: l.spot.into(),
            color: [0, 1, 2].map(|i| l.color[i] * warm[i]),
            strength: strength(kind, l.intensity, unit, angle),
            reach: l.reach,
            angle: if kind == LampKind::Spot { angle * 2.0 } else { 160.0 },
            shadows: l.shadows,
        }
    };
    let thing = |t: WThing| Thing {
        name: t.name,
        class: t.class,
        mesh: at(&t.mesh),
        bones: t.bones,
        materials: t.materials.iter().map(|m| m.as_deref().map(at)).collect(),
        spot: t.spot.into(),
        solid: t.solid,
        visible: t.visible,
        falls: t.falls,
    };
    (l.name.clone(), Level { name: l.name, things: l.things.into_iter().map(thing).collect(), lamps: l.lamps.into_iter().map(lamp).collect(), start: l.start.map(Spot::from), left: l.left, troubles: l.troubles })
}

/// The Unreal Editor that this project was made with.
fn editor(project: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(project).map_err(|e| format!("{} can't be read: {e}", project.display()))?;
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{} is damaged: {e}", project.display()))?;
    let wanted = v["EngineAssociation"].as_str().unwrap_or_default().to_string();
    if let Ok((4, 0..=25)) = super::version(&wanted) {
        return Err(format!("this project is from Unreal {wanted}, which is too old for this way. Package it in Unreal and choose the .exe"));
    }
    let program = |engine: &Path| ["UnrealEditor-Cmd", "UE4Editor-Cmd"].iter().map(|n| engine.join("Engine/Binaries/Win64").join(format!("{n}.exe"))).find(|f| f.is_file());
    let mut places: Vec<PathBuf> = vec![];
    // Engines that somebody has built are written down by a number of their own, others by their version.
    for (key, value) in [(format!(r"HKLM\SOFTWARE\EpicGames\Unreal Engine\{wanted}"), "InstalledDirectory"), (r"HKCU\SOFTWARE\Epic Games\Unreal Engine\Builds".into(), wanted.as_str())] {
        if cfg!(windows) && !wanted.is_empty() {
            let mut c = Command::new("reg");
            c.args(["query", &key, "/v", value]);
            let said = railshot_front::pc::quiet(&mut c).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            places.extend(said.lines().filter_map(|l| l.split_once("REG_SZ")).map(|l| PathBuf::from(l.1.trim())));
        }
    }
    if let Some(data) = std::env::var_os("ProgramData") {
        let list = std::fs::read_to_string(Path::new(&data).join("Epic/UnrealEngineLauncher/LauncherInstalled.dat")).unwrap_or_default();
        let list: serde_json::Value = serde_json::from_str(&list).unwrap_or_default();
        let mine = list["InstallationList"].as_array().into_iter().flatten().filter(|i| i["AppName"] == format!("UE_{wanted}"));
        places.extend(mine.filter_map(|i| i["InstallLocation"].as_str().map(PathBuf::from)));
    }
    // A project that lies in the folder of the engine it belongs to says nothing.
    places.extend(project.ancestors().skip(2).map(Path::to_path_buf));
    places.iter().find_map(|p| program(p)).ok_or_else(|| {
        let name = if super::version(&wanted).is_ok() { format!("Unreal Engine {wanted}") } else { "the Unreal Engine that it was made with".into() };
        format!("{name} isn't installed on this PC. Install it, or package the project and choose the .exe")
    })
}

/// Ends the editor when the work stops for any reason.
struct Running(std::process::Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run_editor(order: &Order, folder: &Path, progress: &Progress) -> Result<(), String> {
    let program = match &order.editor {
        Some(e) => e.clone(),
        None => editor(&order.source)?,
    };
    let script = folder.join("export.py");
    std::fs::write(&script, SCRIPT).map_err(|e| format!("the script for Unreal could not be written: {e}"))?;
    progress.step("Your Unreal Editor writes everything out");
    progress.say("Starting your Unreal Editor in the background. The first time can take minutes", 0.01)?;
    let mut c = Command::new(&program);
    // The plugin for scripts is only turned on for this run, and nothing in the project is changed.
    c.arg(&order.source).args(["-run=pythonscript", "-EnablePlugins=PythonScriptPlugin,EditorScriptingUtilities", "-unattended", "-nopause", "-nosplash", "-NoSound", "-stdout"]);
    let named = format!("-script=\"{}\"", script.display().to_string().replace('\\', "/"));
    #[cfg(windows)]
    {
        // Unreal wants the quotes behind the equals sign.
        use std::os::windows::process::CommandExt;
        c.raw_arg(&named);
    }
    #[cfg(not(windows))]
    c.arg(&named);
    c.env("RAILSHOT_ORDER", serde_json::json!({ "out": folder, "levels": order.levels }).to_string());
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut run = Running(railshot_front::pc::quiet(&mut c).spawn().map_err(|e| format!("{} could not be started: {e}", program.display()))?);
    // What it says has to be taken from it all the time, or it stands still.
    let out = run.0.stdout.take().ok_or("Unreal says nothing")?;
    let listen = std::thread::spawn(move || {
        let (mut wrong, mut last) = (vec![], String::new());
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let l = String::from_utf8_lossy(&l).trim().to_string();
            if (l.contains("Error:") || l.contains("Fatal")) && wrong.len() < 200 {
                wrong.push(l.clone());
            }
            if !l.is_empty() {
                last = l;
            }
        }
        (wrong, last)
    });
    let ended = loop {
        if let Some(s) = run.0.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        let now = std::fs::read_to_string(folder.join("progress.txt")).unwrap_or_default();
        match now.split_once('\n') {
            Some((part, words)) if !words.trim().is_empty() => progress.say(words.trim(), part.parse::<f32>().unwrap_or(0.0) * 0.7)?,
            _ => progress.say("Waiting for your Unreal Editor. The first time can take minutes", 0.01)?,
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    let (wrong, last) = listen.join().unwrap_or_default();
    if folder.join("project.json").is_file() {
        return Ok(());
    }
    let all = wrong.join("\n").to_lowercase();
    Err(if all.contains("pythonscript") {
        "Unreal could not run scripts. Open the project in Unreal, turn on the plugin Python Editor Script Plugin, and try again".into()
    } else if all.contains("module") && (all.contains("missing") || all.contains("different engine")) {
        "the project's C++ has to be built first. Open it once in Unreal, which builds it, and try again".into()
    } else {
        format!("Unreal ended without writing anything ({ended}). Its last words: {}", wrong.last().unwrap_or(&last).chars().take(300).collect::<String>())
    })
}

pub fn bring(order: &Order, progress: &Progress) -> Result<Made, String> {
    if !order.source.is_file() {
        return Err(format!("there is no project at {}", order.source.display()));
    }
    // Unreal needs whole paths, since it runs in a folder of its own.
    let root = std::path::absolute(&order.root).map_err(|e| e.to_string())?;
    let order = &Order { source: std::path::absolute(&order.source).map_err(|e| e.to_string())?, root: root.clone(), ..order.clone() };
    let folder = root.join(".railshot/unreal").join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|e| format!("{} could not be made: {e}", folder.display()))?;
    let done = run_editor(order, &folder, progress).and_then(|()| read(order, &folder, progress));
    let _ = std::fs::remove_dir_all(&folder);
    done
}

fn read(order: &Order, folder: &Path, progress: &Progress) -> Result<Made, String> {
    let mut g = Exported::open(folder)?;
    if let Some(e) = g.all.failed.take() {
        return Err(e);
    }
    let game = Some(std::mem::take(&mut g.all.game)).filter(|n| !n.is_empty()).unwrap_or_else(|| called(&order.source.display().to_string().replace('\\', "/")));
    let levels: Vec<(String, Level)> = std::mem::take(&mut g.all.levels).into_iter().map(level).collect();
    let spare = if order.levels.is_empty() { g.all.meshes.iter().filter(|m| m.1.bones).map(|m| (at(m.0), true)).collect() } else { vec![] };
    let mut made = Made { game: game.clone(), ..Default::default() };
    let troubles = std::mem::take(&mut g.all.troubles);
    let more = troubles.len().saturating_sub(8);
    made.notes.extend(troubles.into_iter().take(8));
    if more > 0 {
        made.notes.push(format!("{more} more things could not be written by Unreal {}", g.all.unreal));
    }
    let spare = super::make::Spare { models: spare, ..Default::default() };
    let mut made = make(&mut g, levels, spare, made, order, &progress.part(0.7, 0.95))?;
    made.movements = 0;

    progress.step("Movements");
    // Movements go to every model that was made of the same character.
    let models = order.root.join("models");
    let count = g.all.movements.len().max(1);
    let mut library = crate::assets::Library::default();
    for (i, m) in g.all.movements.iter().enumerate() {
        progress.say(format!("Movement {} of {count}: {}", i + 1, m.name), 0.95 + 0.04 * i as f32 / count as f32)?;
        for name in made.names.get(&at(&m.mesh).path).into_iter().flatten() {
            let done = inside(folder, &m.file).and_then(|f| library.need(&models, name).and_then(|_| library.import_motion(&models, name, &f, Some(&m.name))));
            match done {
                Ok(_) => made.movements += 1,
                Err(e) if e == STOPPED => return Err(e),
                Err(e) => made.notes.push(format!("The movement {}: {e}", m.name)),
            }
        }
    }
    progress.step("Sounds and Blueprints");
    let mut names = super::Names::default();
    for (path, file) in &g.all.sounds {
        let to = order.root.join("sounds").join(format!("{}.wav", names.of(&game, &called(path), path)));
        match keep_file(folder, file, &to) {
            Ok(()) => made.sounds += 1,
            Err(e) => made.notes.push(format!("The sound {}: {e}", called(path))),
        }
    }
    // What the game does is for reading, so that its rules can be written again.
    let mut code = code::write(&order.root, &game, &order.source, &[], None, &mut made.notes, &progress.part(0.99, 1.0))?;
    let mut names = super::Names::default();
    for (path, file) in &g.all.blueprints {
        if keep_file(folder, file, &order.root.join(&code.folder).join("blueprints").join(format!("{}.t3d", names.of("", &called(path), path)))).is_ok() {
            made.blueprints += 1;
        }
    }
    code.blueprints = made.blueprints;
    if code.blueprints > 0 || code.source.is_some() {
        code::about(&order.root, &code)?;
        made.code = Some(code);
    }
    progress.say("Done", 1.0)?;
    Ok(made)
}

fn keep_file(folder: &Path, file: &str, to: &Path) -> Result<(), String> {
    let from = inside(folder, file)?;
    std::fs::create_dir_all(to.parent().unwrap_or(to)).and_then(|_| std::fs::copy(from, to)).map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole way, with a small program in place of the Unreal Editor that answers as it would.
    #[test]
    fn a_project_comes_in_through_its_editor() {
        let Some(python) = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("-c").arg("import wave").output().is_ok_and(|o| o.status.success())) else {
            eprintln!("there is no Python here, so nothing was tried");
            return;
        };
        let root = std::env::temp_dir().join(format!("railshot-unreal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("theirs")).unwrap();
        let project = root.join("theirs/MyYard.uproject");
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").display().to_string();
        let text = include_str!("../../tests/unreal_stand_in.py").replace("os.environ[\"RAILSHOT_TESTS\"]", &format!("{tests:?}"));
        std::fs::write(&project, text).unwrap();
        let mut order = Order::new(project, root.join("mine"));
        order.editor = Some(python.into());
        let made = super::super::run(&order, &Progress::default()).unwrap();
        println!("{made:#?}");

        assert_eq!(made.scenes, ["my-yard-yard"], "a level that is part of another is no scene of its own");
        assert_eq!((made.objects, made.lights, made.movements, made.sounds, made.blueprints), (3, 2, 1, 1, 1));
        // The slab as it is, the red and mirrored one, and the character that stands in no level.
        assert_eq!(made.models.len(), 3);
        assert!(made.notes.iter().all(|n| !n.starts_with("Material")), "{:?}", made.notes);
        assert!(!root.join("mine/.railshot/unreal").read_dir().is_ok_and(|mut d| d.next().is_some()), "nothing is left lying around");
        let mine = crate::doc::Doc::open(&root.join("mine"), Some("my-yard-yard")).unwrap();
        let s = &mine.scene;
        let slab = s.objects.iter().find(|o| o.name == "Slab").unwrap();
        // 100, 200, 300 centimetres in Unreal, whose height is the last number.
        let near = glam::Vec3::from(slab.position).distance(glam::Vec3::new(1.0, 3.0, 2.0));
        assert!(near < glam::Vec3::from(slab.size).length(), "{:?}", slab.position);
        let model = &mine.library.models[mine.library.find(slab.model.as_deref().unwrap()).unwrap()].1;
        let red = model.surfaces[0].color.as_ref().unwrap().get_pixel(0, 0).0;
        assert!(red[0] > 150 && red[1] < 60, "the picture of the instance counts, not that of its base: {red:?}");
        assert!((s.environment.sun_height - 90.0).abs() < 0.1);
        assert!(s.spawn[2] < -2.9 && (s.spawn_yaw.abs() - 180.0).abs() < 0.1, "{:?} {}", s.spawn, s.spawn_yaw);
        let bend = made.models.iter().find(|m| m.contains("bend")).unwrap();
        let mut library = crate::assets::Library::default();
        library.need(&root.join("mine/models"), bend).unwrap();
        assert!(library.models[0].1.rig.as_ref().unwrap().names().contains(&"A_Bow"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

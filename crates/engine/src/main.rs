//! Railshot: one program that is both the game and its editor.

mod app;
mod arms;
mod assets;
mod audio;
mod blender;
mod character;
mod cloth;
mod clothes;
mod clips;
mod controls;
mod discord;
mod detail;
mod dlss;
mod doc;
mod dome;
mod drawing;
mod drawn;
mod editor;
mod figures;
mod foes;
mod hidden;
mod import;
mod kept;
mod kit;
mod graphics;
mod ground;
mod land;
mod lanes;
mod levels;
mod living;
mod cutscene;
mod limbs;
mod limp;
mod look;
mod materials;
mod meadow;
mod menu;
mod mesh;
mod motion;
mod nav;
mod pad;
mod pc;
mod perf;
mod plan;
mod play;
mod player;
mod rays;
mod ready;
mod reflex;
mod remote;
mod render;
mod rig;
mod roblox;
mod runs;
mod save;
mod scene;
mod script;
mod ship;
mod shooter;
mod snap;
mod solid;
mod sound;
mod starters;
mod strew;
mod studio;
mod surface;
mod surround;
mod tray;
mod unreal;
mod simready;
mod usd;
mod vfx;
mod voice;
mod world;

use std::path::PathBuf;

const HELP: &str = "\
railshot [options]
  --program           the program as people see it: its home page first, with everything else in the same window
  --edit              start in the editor (F1 switches at any time)
  --open PART         with --program or --edit: start in scene, map, land, characters, motions, looks, graphics, blocks,
                      assets, effects, weapons, menus, cutscenes, music, controls, scripts or unreal
  --import FILE       with --edit: bring in a model and put it in the scene
  --from-unreal FILE  bring in your own game made with Unreal Engine, from its .uproject or its packaged .exe, and close
  --unreal-editor FILE  with --from-unreal and a .uproject: its UnrealEditor-Cmd.exe, if it isn't found
  --unreal-key        with --from-unreal: asks for the key you gave your project, if you encrypted it
  --unreal-version V  with --from-unreal: such as 5.4, if it can't be told from the game
  --unreal-pick LIST  with --from-unreal and a packaged .exe: only these, by their names or paths, with commas between them
  --unreal-assets FILE  list every model, character, animation, material, picture and sound in your own packaged game, and close
  --unreal-code FILE  write out what your own game does, for AI tools to convert, and close
  --make-usmap FILE   write the .usmap of your own game beside its .exe, and close
  --scene NAME        open scenes/NAME.json
  --game NAME         start a ready-made game: village-quest, neon-city, side-platformer, sky-islands,
                      dungeon-escape, top-down-forest, moon-base,
                      shrine-hill, ember-ruins, raider-keep, target-town, terracotta,
                      wild-valley, rooftop-run, gaslight-lanes, rune-vale or blank
  --shooter MAP       open the tactical shooter: Scene for the open scene, or Skins for the shooting range
  --shooter-data FOLDER  another folder with maps and weapons for it
  --style NAME        the graphics style for --game, such as cartoon
  --size WxH          size of the picture, such as 2560x1440
  --fullscreen        fill the screen (F11 switches at any time)
  --vsync             follow the screen instead of running free
  --backend NAME      vulkan (default) or dx12
  --quality LEVEL     low, medium, high (default) or ultra
  --upscale MODE      off (default), native, quality, balanced or performance: draw smaller and scale up
  --dlss MODE         let NVIDIA's DLSS do the upscaling: on or off (default). Only in builds that have it
  --reflex MODE       lower input delay on NVIDIA cards: off, on or boost
  --rays              ray traced shadows and reflections, on graphics cards that can do it
  --msaa N            smoothing of edges: 1 or 4 (default)
  --latency N         frames that may wait in line: 1 to 3, 2 is the default
  --bench SECONDS     fly a fixed route, save a report and close
  --mute              no sound
  --export-sound NAME write a piece from the studio to reports/NAME.wav, with a picture and measurements, and close
  --background        no window and no sound, only one icon in the system tray for all engines
  --film-clips        with --background: film the changes of AI tools that are waiting for it, and close. Engines start it themselves
  --test NAME         a name of its own, so that several can run in one project at the same time
  --about TEXT        what this test tries out, for the person who clicks the icon
  --as-player         play the project as its players will see it: from its first scene, without the editor
  --export            make the project's game as game.json says, in the folder exports, and close
  --export-with FILE  the same with another railshot.exe, such as the one for Windows when this is Linux
  --block-pictures    make the pictures of all building blocks for the editor, with --size 640x640, and close
  --no-focus          don't take the keyboard from the program in front
  --root FOLDER       the project folder, when started from somewhere else
  --tray              only the icon and its window, for engines that run already. They start it themselves";

pub struct Args {
    pub root: PathBuf,
    pub scene: Option<String>,
    pub game: Option<String>,
    pub style: Option<String>,
    pub edit: bool,
    pub open: Option<railshot_front::home::Desk>,
    pub program: bool,
    pub import: Option<PathBuf>,
    /// An Unreal game to bring in before closing.
    pub unreal: Option<PathBuf>,
    pub unreal_editor: Option<PathBuf>,
    pub unreal_key: Option<String>,
    pub unreal_version: Option<(u32, u32)>,
    pub usmap: Option<PathBuf>,
    pub unreal_code: Option<PathBuf>,
    pub unreal_assets: Option<PathBuf>,
    pub unreal_pick: Vec<String>,
    pub size: (u32, u32),
    pub fullscreen: bool,
    pub mute: bool,
    pub no_focus: bool,
    pub background: bool,
    /// Only here to film clips of what AI tools have changed.
    pub films: bool,
    pub test: Option<String>,
    pub about: String,
    /// The AI tool that started it, and a mark that tells one of its sessions from another.
    pub by: String,
    pub owner: Option<String>,
    pub export_sound: Option<String>,
    /// Make the game out of this program and close.
    pub export: Option<PathBuf>,
    /// Take the pictures of all building blocks for the editor, for those who add blocks.
    pub block_pictures: bool,
    pub bench: Option<f32>,
    /// Where saved games and the player's settings go. Left out, it is a folder for trying things out.
    pub place: Option<save::Place>,
    pub render: render::Options,
    /// A game for players, without anything of the editor: an exported one, or a try of how it will be.
    pub player: Option<ship::Shipped>,
    /// Begin in the tactical shooter.
    pub shooter: Option<shooter::Start>,
}

impl Args {
    fn new() -> Self {
        Self {
            root: PathBuf::new(),
            scene: None,
            game: None,
            style: None,
            edit: false,
            open: None,
            program: false,
            import: None,
            unreal: None,
            unreal_editor: None,
            unreal_key: None,
            unreal_version: None,
            usmap: None,
            unreal_code: None,
            unreal_assets: None,
            unreal_pick: vec![],
            size: (1600, 900),
            fullscreen: false,
            mute: false,
            no_focus: false,
            background: false,
            films: false,
            test: None,
            about: String::new(),
            by: String::new(),
            owner: None,
            export_sound: None,
            export: None,
            block_pictures: false,
            bench: None,
            place: None,
            render: render::Options::default(),
            player: None,
            shooter: None,
        }
    }
}

fn args() -> Result<Args, String> {
    let mut a = Args::new();
    let mut root = None;
    let mut as_player = false;
    let mut list = std::env::args().skip(1);
    while let Some(arg) = list.next() {
        let mut value = || list.next().ok_or(format!("{arg} needs a value"));
        let number = |v: String| v.parse::<u32>().map_err(|_| format!("'{v}' is not a number"));
        match arg.as_str() {
            "--edit" => a.edit = true,
            "--open" => {
                use railshot_front::home::Desk;
                let v = value()?;
                a.open = Some(Desk::find(&v).ok_or(format!("'{v}' is not scene, map, land, characters, motions, looks, graphics, blocks, assets, effects, weapons, menus, cutscenes, music, controls, scripts or unreal"))?);
            }
            "--program" => (a.program, a.edit) = (true, true),
            "--import" => a.import = Some(PathBuf::from(value()?)),
            "--from-unreal" => a.unreal = Some(PathBuf::from(value()?)),
            "--unreal-editor" => a.unreal_editor = Some(PathBuf::from(value()?)),
            "--unreal-key" => {
                // Typed and not given with the command, where it would stay in the list of commands.
                eprintln!("The key of your game:");
                let mut key = String::new();
                std::io::stdin().read_line(&mut key).map_err(|e| e.to_string())?;
                a.unreal_key = Some(key.trim().into());
            }
            "--unreal-version" => a.unreal_version = Some(unreal::version(&value()?)?),
            "--unreal-assets" => a.unreal_assets = Some(PathBuf::from(value()?)),
            "--unreal-pick" => a.unreal_pick = value()?.split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect(),
            "--unreal-code" => a.unreal_code = Some(PathBuf::from(value()?)),
            "--make-usmap" => a.usmap = Some(PathBuf::from(value()?)),
            "--scene" => a.scene = Some(value()?),
            "--game" => a.game = Some(value()?),
            "--shooter" => a.shooter.get_or_insert_default().map = value()?,
            "--shooter-data" => a.shooter.get_or_insert_default().folder = PathBuf::from(value()?),
            "--style" => a.style = Some(value()?),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size looks like 1920x1080")?;
                a.size = (number(w.into())?.clamp(320, 16384), number(h.into())?.clamp(200, 16384));
            }
            "--fullscreen" => a.fullscreen = true,
            "--vsync" => a.render.vsync = true,
            "--backend" => {
                a.render.backend = match value()?.as_str() {
                    "vulkan" => wgpu::Backends::VULKAN,
                    "dx12" => wgpu::Backends::DX12,
                    other => return Err(format!("unknown backend '{other}'")),
                }
            }
            "--quality" => {
                let v = value()?;
                a.render.quality = render::Quality::parse(&v).ok_or(format!("'{v}' is not low, medium, high or ultra"))?;
            }
            "--upscale" => {
                let v = value()?;
                a.render.upscale = render::Upscale::parse(&v).ok_or(format!("'{v}' is not off, native, quality, balanced or performance"))?;
            }
            "--dlss" => {
                a.render.dlss = match value()?.as_str() {
                    "on" if !dlss::BUILT_IN => return Err("this build has no DLSS. It has to be built with the dlss feature, see the README".into()),
                    "on" => true,
                    "off" => false,
                    v => return Err(format!("'{v}' is not on or off")),
                }
            }
            "--reflex" => a.render.reflex = reflex::Reflex::parse(&value()?)?,
            "--rays" => a.render.rays = true,
            "--msaa" => a.render.msaa = if number(value()?)? > 1 { 4 } else { 1 },
            "--latency" => a.render.latency = number(value()?)?.clamp(1, 3),
            "--bench" => a.bench = Some(value()?.parse::<f32>().map_err(|e| e.to_string())?.clamp(1.0, 120.0)),
            "--mute" => a.mute = true,
            "--export-sound" => a.export_sound = Some(value()?),
            "--export" => a.export = Some(std::env::current_exe().map_err(|e| e.to_string())?),
            "--export-with" => a.export = Some(PathBuf::from(value()?)),
            "--block-pictures" => (a.block_pictures, a.edit, a.open) = (true, true, Some(railshot_front::home::Desk::Blocks)),
            "--as-player" => as_player = true,
            "--background" => a.background = true,
            "--film-clips" => a.films = true,
            "--test" => a.test = Some(value()?),
            "--about" => a.about = value()?.chars().take(200).collect(),
            "--by" => a.by = value()?.chars().take(60).collect(),
            "--owner" => a.owner = Some(value()?),
            "--no-focus" => a.no_focus = true,
            "--root" => root = Some(PathBuf::from(value()?)),
            "--licenses" => {
                println!("{}", motion::library::LICENSE);
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown option '{other}'\n\n{HELP}")),
        }
    }
    a.root = root.or_else(find_root).ok_or("the project folder was not found. Use --root")?;
    if a.program && a.scene.is_none() {
        // Where the person was the last time.
        a.scene = railshot_front::project::last_scene(&a.root);
    }
    if as_player {
        let mut project = ship::Project::of(&a.root, "", doc::START_SCENE)?;
        if let Some(scene) = a.scene.take() {
            project.start = scene;
        }
        a.player(ship::Shipped { project, root: a.root.clone() });
    }
    Ok(a)
}

impl Args {
    /// As the settings of the game say.
    fn player(&mut self, s: ship::Shipped) {
        let p = &s.project;
        (self.root, self.scene) = (s.root.clone(), Some(p.start.clone()));
        self.fullscreen = p.opens == ship::Opens::FullScreen;
        (self.render.quality, self.render.vsync) = (p.quality, p.vsync);
        self.player = Some(s);
    }

    /// Of an exported game. Players get no options of the engine, only a few for a PC that has trouble with the usual ones.
    fn exported(s: ship::Shipped) -> Self {
        let mut a = Self::new();
        a.place = Some(save::Place::own(&s.project.id));
        a.player(s);
        let list: Vec<String> = std::env::args().skip(1).collect();
        for (i, arg) in list.iter().enumerate() {
            match arg.as_str() {
                "--windowed" => a.fullscreen = false,
                "--fullscreen" => a.fullscreen = true,
                "--mute" => a.mute = true,
                "--dx12" => a.render.backend = wgpu::Backends::DX12,
                "--quality" => a.render.quality = list.get(i + 1).and_then(|q| render::Quality::parse(q)).unwrap_or(a.render.quality),
                _ => {}
            }
        }
        a
    }
}

/// The project is the nearest folder that has a `scenes` folder, from here or from the program upwards.
/// For an installed engine it is the one that the start window keeps.
fn find_root() -> Option<PathBuf> {
    let start = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    start.into_iter().flatten().find_map(|p| p.ancestors().find(|a| a.join("scenes").is_dir()).map(Into::into)).or_else(chosen_project)
}

fn chosen_project() -> Option<PathBuf> {
    let text = std::fs::read_to_string(runs::home()?.join("start.json")).ok()?;
    let start: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(PathBuf::from(start["project"].as_str()?)).filter(|p| p.is_dir())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--tray") {
        return tray::run();
    }
    if let Some(game) = ship::find() {
        let name = game.as_ref().map_or("This game", |g| g.project.name.as_str()).to_string();
        // Players have no window with the words of a program in it.
        let (usual, called) = (std::panic::take_hook(), name.clone());
        std::panic::set_hook(Box::new(move |p| {
            usual(p);
            ship::complain(&called, &format!("The game had to stop: {p}"));
        }));
        if let Err(e) = game.map(Args::exported).and_then(app::run) {
            ship::complain(&name, &e);
            std::process::exit(1);
        }
        return;
    }
    let run = |a: Args| {
        let tell = |r: serde_json::Result<String>| println!("{}", r.unwrap_or_default());
        if let Some(name) = &a.export_sound {
            studio::export(&a.root, name).map(|r| tell(serde_json::to_string_pretty(&r)))
        } else if let Some(from) = &a.usmap {
            unreal::packed::usmap(from, None, &Default::default()).map(|m| tell(serde_json::to_string_pretty(&m)))
        } else if let Some(from) = &a.unreal_code {
            let mut order = unreal::Order::new(from.clone(), a.root.clone());
            (order.key, order.version) = (a.unreal_key.clone(), a.unreal_version);
            unreal::only_code(&order, &Default::default()).map(|(c, notes)| tell(serde_json::to_string_pretty(&serde_json::json!({ "code": c, "notes": notes }))))
        } else if let Some(from) = &a.unreal_assets {
            let mut order = unreal::Order::new(from.clone(), a.root.clone());
            (order.key, order.version) = (a.unreal_key.clone(), a.unreal_version);
            unreal::inside::open(&order, &Default::default()).map(|g| tell(serde_json::to_string_pretty(&*g.items)))
        } else if let Some(from) = &a.unreal {
            let mut order = unreal::Order::new(from.clone(), a.root.clone());
            (order.key, order.version, order.editor) = (a.unreal_key.clone(), a.unreal_version, a.unreal_editor.clone());
            order.levels.extend(a.scene.clone());
            order.assets = a.unreal_pick.clone();
            unreal::run(&order, &Default::default()).map(|m| tell(serde_json::to_string_pretty(&m)))
        } else if let Some(from) = &a.export {
            let project = ship::Project::of(&a.root, "", a.scene.as_deref().unwrap_or(doc::START_SCENE))?;
            ship::export(&a.root, &project, from, &Default::default()).map(|m| tell(serde_json::to_string_pretty(&m)))
        } else {
            app::run(a)
        }
    };
    if let Err(e) = args().and_then(run) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

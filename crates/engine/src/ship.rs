//! A project as a game of its own: its settings in `game.json`, which files belong to it, and the program that is made of them.
//!
//! An exported game is a copy of this program with the game's icon and name. Its files are behind the program in the same
//! file, or in a folder called `game` beside it. It has no editor, and no AI tool can reach it.

pub mod face;
mod program;

use crate::assets::plain_name;
use crate::render::Quality;
use crate::scene::Rgb;
use flate2::Compression;
use flate2::read::{DeflateDecoder, DeflateEncoder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The folders of a project that games can use. A feature with a folder of its own has to add it here.
pub const FOLDERS: &[&str] = &[
    "scenes",
    "scripts",
    "models",
    "materials",
    "sounds",
    "characters",
    "styles",
    "effects",
    "menus",
    "badges",
    "pictures",
    "fonts",
    "skins",
    "charms",
    "voices",
];
/// Files beside them that always go along.
const FILES: &[&str] = &[
    SETTINGS,
    "style.json",
    "discord.json",
    "controls.json",
    ICON,
];
const SETTINGS: &str = "game.json";
/// The person's own icon, if they chose one.
const ICON: &str = "game-icon.png";
/// The folder beside the program, unless everything is in one file.
const BESIDE: &str = "game";
pub const OUT: &str = "exports";
/// Stands behind a program that is a game.
const MARK: &[u8; 16] = b"RAILSHOT GAME 1\n";
const LARGEST_TEXT: u64 = 16_000_000;

/// How a game begins for its players.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opens {
    #[default]
    FullScreen,
    Window,
}

/// What comes out of an export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// One program with everything in it.
    #[default]
    OneFile,
    /// The program and a folder with its files. Stores such as Steam then only send what has changed.
    Folder,
}

/// The simple icons to choose from, by name.
pub const SYMBOLS: [(&str, &str); 12] = {
    use railshot_front::look::icon;
    [
        ("game", icon::GAMES),
        ("spark", icon::SPARK),
        ("star", icon::STAR),
        ("gem", icon::GEM),
        ("shield", icon::SHIELD),
        ("cube", icon::CUBE),
        ("moon", icon::MOON),
        ("sun", icon::SUN),
        ("globe", icon::GLOBE),
        ("rock", icon::ROCK),
        ("smile", icon::SMILE),
        ("play", icon::PLAY),
    ]
};

/// `game.json` in the project folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    /// What players read: in the title of the window, in Windows and while it starts.
    pub name: String,
    /// The name of the program without `.exe`.
    pub program: String,
    /// Where the saves of players are kept. It begins as the name and then stays, or they would lose them.
    pub id: String,
    pub maker: String,
    pub version: String,
    /// The scene that a game begins with.
    pub start: String,
    /// An icon from `SYMBOLS` on this colour, unless the project has a picture of its own.
    pub symbol: String,
    pub color: Rgb,
    pub opens: Opens,
    pub quality: Quality,
    /// Follow the screen instead of running as fast as it can.
    pub vsync: bool,
    pub show_fps: bool,
    pub form: Form,
    /// Also a zip file, because many programs don't let people send each other an exe.
    pub zip: bool,
    /// Take every scene and every file, not only what the start leads to.
    pub everything: bool,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: String::new(),
            program: String::new(),
            id: String::new(),
            maker: String::new(),
            version: "1.0".into(),
            start: String::new(),
            symbol: SYMBOLS[0].0.into(),
            color: Rgb::hex(0xff4b12),
            opens: Opens::default(),
            quality: Quality::High,
            vsync: false,
            show_fps: false,
            form: Form::default(),
            zip: false,
            everything: false,
        }
    }
}

impl Project {
    pub fn load(root: &Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(root.join(SETTINGS)) {
            Ok(text) => serde_json::from_str(&text)
                .map(Some)
                .map_err(|e| format!("{SETTINGS}: {e}")),
            Err(_) => Ok(None),
        }
    }
    /// The settings of a project, or good ones for a project that has none yet. The open scene gives the name and the start.
    pub fn of(root: &Path, title: &str, scene: &str) -> Result<Self, String> {
        let mut p = Self::load(root)?.unwrap_or_default();
        if p.name.trim().is_empty() {
            // A scene that nobody gave a title is called like its file.
            p.name = match title.trim() {
                "" => "My game".into(),
                t if t == scene => railshot_front::pc::title(t),
                t => t.into(),
            };
        }
        if p.program.is_empty() {
            p.program = file_name(&p.name);
        }
        if p.start.is_empty() {
            p.start = scene.into();
        }
        Ok(p)
    }
    pub fn save(&mut self, root: &Path) -> Result<(), String> {
        self.check()?;
        if self.id.is_empty() {
            self.id = file_name(&self.name);
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        railshot_front::pc::write(&root.join(SETTINGS), &text)
    }
    /// What is wrong with it, in words for the person.
    pub fn check(&self) -> Result<(), String> {
        let long = |what: &str, t: &str, most: usize| {
            if t.chars().count() > most {
                Err(format!("the {what} is too long"))
            } else {
                Ok(())
            }
        };
        long("name", &self.name, 80)?;
        long("maker", &self.maker, 80)?;
        if self.name.trim().is_empty() {
            return Err("the game needs a name".into());
        }
        check_file(&self.program)?;
        if !self.id.is_empty() {
            check_file(&self.id)?;
        }
        let parts: Vec<_> = self.version.split('.').collect();
        if parts.len() > 4 || parts.iter().any(|p| p.parse::<u16>().is_err()) {
            return Err("the version looks like 1.0 or 1.2.3".into());
        }
        if !self.start.is_empty() {
            plain_name(&self.start)?;
        }
        if !SYMBOLS.iter().any(|s| s.0 == self.symbol) {
            return Err(format!(
                "there is no symbol '{}'. There are: {}",
                self.symbol,
                SYMBOLS.map(|s| s.0).join(", ")
            ));
        }
        Ok(())
    }
}

/// A name for a file as close as possible to these words.
pub fn file_name(words: &str) -> String {
    let t: String = words
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let t: String = t
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    let t = t.trim_matches(['.', ' ']).to_string();
    if check_file(&t).is_ok() {
        t
    } else {
        "My game".into()
    }
}

/// Windows doesn't allow every name.
fn check_file(n: &str) -> Result<(), String> {
    let first = n
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let taken = ["CON", "PRN", "AUX", "NUL"].contains(&&*first)
        || first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.ends_with(|c: char| c.is_ascii_digit());
    let bad = n
        .chars()
        .find(|c| c.is_control() || r#"<>:"/\|?*"#.contains(*c));
    if n.trim().is_empty() {
        Err("the program needs a name".into())
    } else if let Some(c) = bad {
        Err(format!("the program's name can't have {c} in it"))
    } else if taken
        || n.starts_with([' ', '.'])
        || n.ends_with([' ', '.'])
        || n.chars().count() > 80
    {
        Err(format!(
            "Windows doesn't allow a program to be called '{n}'"
        ))
    } else {
        Ok(())
    }
}

// The icon.

pub fn own_icon(root: &Path) -> Option<image::RgbaImage> {
    Some(image::open(root.join(ICON)).ok()?.to_rgba8())
}

/// The icon of a game, 256 pixels wide: the person's own, or the symbol.
pub fn icon(root: &Path, p: &Project) -> Result<image::RgbaImage, String> {
    own_icon(root).map_or_else(|| symbol(&p.symbol, p.color), Ok)
}

fn symbol(name: &str, color: Rgb) -> Result<image::RgbaImage, String> {
    use resvg::{tiny_skia, usvg};
    let path = SYMBOLS
        .iter()
        .find(|s| s.0 == name)
        .unwrap_or(&SYMBOLS[0])
        .1;
    let part = |k: f32| Rgb(color.0.map(|v| (v as f32 * k).min(255.0) as u8));
    let [r, g, b] = color.0.map(|v| v as f32);
    // Dark on bright colours, as on our own orange buttons, and white on dark ones.
    let ink = if r * 0.3 + g * 0.59 + b * 0.11 > 165.0 {
        "#140a06"
    } else {
        "#ffffff"
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs><linearGradient id="a" x1="0" y1="0" x2="0.35" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><rect x="6" y="6" width="244" height="244" rx="56" fill="url(#a)"/><g transform="translate(50 50) scale(6.5)"><path d="{path}" fill="none" stroke="{ink}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></g></svg>"##,
        part(1.12),
        part(0.72),
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|e| e.to_string())?;
    let mut map = tiny_skia::Pixmap::new(256, 256).ok_or("no room for the icon")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut map.as_mut());
    let bytes = map
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(256, 256, bytes).ok_or("no icon".into())
}

/// Make any picture the project's icon. A square is cut out of the middle, unless it has an empty ground that can be made larger.
pub fn keep_icon(root: &Path, picture: image::RgbaImage) -> Result<(), String> {
    let (w, h) = picture.dimensions();
    if w < 16 || h < 16 {
        return Err("the picture is too small for an icon".into());
    }
    let clear = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
        .iter()
        .all(|(x, y)| picture.get_pixel(*x, *y)[3] < 128);
    let square = if clear {
        let side = w.max(h);
        let mut all = image::RgbaImage::new(side, side);
        image::imageops::replace(
            &mut all,
            &picture,
            ((side - w) / 2) as i64,
            ((side - h) / 2) as i64,
        );
        all
    } else {
        let side = w.min(h);
        image::imageops::crop_imm(&picture, (w - side) / 2, (h - side) / 2, side, side).to_image()
    };
    image::imageops::resize(&square, 256, 256, image::imageops::FilterType::Lanczos3)
        .save(root.join(ICON))
        .map_err(|e| format!("the icon could not be saved: {e}"))
}

/// A view of the game as its icon, with the round corners that icons have.
pub fn keep_view(root: &Path, view: image::RgbaImage) -> Result<(), String> {
    let side = view.width().min(view.height());
    let (x, y) = ((view.width() - side) / 2, (view.height() - side) / 2);
    let mut i = image::imageops::resize(
        &*image::imageops::crop_imm(&view, x, y, side, side),
        256,
        256,
        image::imageops::FilterType::Lanczos3,
    );
    for (x, y, p) in i.enumerate_pixels_mut() {
        let out = |v: u32| ((v as f32 + 0.5 - 128.0).abs() - 72.0).max(0.0);
        p[3] = ((56.5 - out(x).hypot(out(y))).clamp(0.0, 1.0) * 255.0) as u8;
    }
    keep_icon(root, i)
}

pub fn keep_icon_file(root: &Path, file: &Path) -> Result<(), String> {
    let show = |e: String| {
        format!(
            "{} can't be used as an icon: {e}",
            file.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    if std::fs::metadata(file)
        .map_err(|e| show(e.to_string()))?
        .len()
        > 64_000_000
    {
        return Err(show("it is too large".into()));
    }
    let bytes = std::fs::read(file).map_err(|e| show(e.to_string()))?;
    // By what it is and not by its name, which is often wrong for pictures from the web.
    keep_icon(
        root,
        image::load_from_memory(&bytes)
            .map_err(|e| show(e.to_string()))?
            .to_rgba8(),
    )
}

/// Back to the symbol.
pub fn drop_icon(root: &Path) -> Result<(), String> {
    let f = root.join(ICON);
    if f.is_file() {
        std::fs::remove_file(f).map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

// Which files belong to a game.

/// What goes along.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// With / between folders, as they are named in the project.
    pub files: Vec<String>,
    pub scenes: Vec<String>,
    pub bytes: u64,
    /// What the person should know before they send it to others.
    pub notes: Vec<String>,
}

/// One scene, model or sound: the files that share a name in one of the folders.
struct Item {
    folder: &'static str,
    name: String,
    files: Vec<(String, u64)>,
}

fn walk(root: &Path, at: &str, files: &mut Vec<(String, u64)>) {
    for e in std::fs::read_dir(root.join(at))
        .into_iter()
        .flatten()
        .flatten()
    {
        let (Ok(kind), Some(name)) = (e.file_type(), e.file_name().to_str().map(String::from))
        else {
            continue;
        };
        let path = format!("{at}/{name}");
        if name.starts_with('.') || name.ends_with(".tmp") {
            continue;
        }
        if kind.is_dir() {
            walk(root, &path, files);
        } else if kind.is_file() {
            files.push((path, e.metadata().map_or(0, |m| m.len())));
        }
    }
}

fn items(root: &Path) -> Vec<Item> {
    let mut all: BTreeMap<(&'static str, String), Vec<(String, u64)>> = BTreeMap::new();
    for folder in FOLDERS.iter().copied() {
        let mut files = vec![];
        walk(root, folder, &mut files);
        for f in files {
            let first = f.0[folder.len() + 1..].split('/').next().unwrap_or("");
            let name = if f.0.matches('/').count() == 1 {
                first.rsplit_once('.').map_or(first, |n| n.0)
            } else {
                first
            };
            if !(folder == "scenes" && name.ends_with("-unsaved")) {
                all.entry((folder, name.to_string())).or_default().push(f);
            }
        }
    }
    all.into_iter()
        .map(|((folder, name), files)| Item {
            folder,
            name,
            files,
        })
        .collect()
}

/// The texts that stand in something, and the beginnings of those that a script puts together.
#[derive(Default)]
struct Words {
    whole: HashSet<String>,
    begins: Vec<String>,
}

impl Words {
    fn json(&mut self, v: &Value) {
        match v {
            Value::String(s) => {
                // "badge:NAME" on a menu, and "rank-{rank}", whose end comes from a value.
                if let Some(n) = s.strip_prefix("badge:") {
                    self.whole.insert(n.into());
                }
                if let Some((b, _)) = s
                    .split_once('{')
                    .filter(|b| !b.0.is_empty() && !b.0.contains(' '))
                {
                    self.begins.push(b.trim_start_matches("badge:").into());
                }
                self.whole.insert(s.clone());
            }
            Value::Array(a) => a.iter().for_each(|v| self.json(v)),
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                self.whole.insert(k.clone());
                // The banner of a skin has a badge for each knock-out in a row: NAME-1, NAME-2 and so on.
                if let Some(b) = v.as_str().filter(|b| k == "banner" && !b.is_empty()) {
                    self.begins.push(format!("{b}-"));
                }
                self.json(v);
            }),
            _ => {}
        }
    }

    fn script(&mut self, text: &str) {
        let mut rest = text;
        while let Some(i) = rest.find(['"', '\'', '`', '-']) {
            let mark = rest[i..].chars().next().unwrap_or('"');
            let after = &rest[i + 1..];
            if mark == '-' {
                // A remark, in which quotation marks mean nothing.
                rest = match after.strip_prefix('-') {
                    Some(r) if r.starts_with("[[") => r.split_once("]]").map_or("", |s| s.1),
                    Some(r) => r.split_once('\n').map_or("", |s| s.1),
                    None => after,
                };
                continue;
            }
            let (mut word, mut escaped, mut end, mut open) =
                (String::new(), false, after.len(), false);
            for (n, c) in after.char_indices() {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                    continue;
                } else if c == mark || c == '\n' && mark != '`' {
                    end = n + c.len_utf8();
                    break;
                } else if mark == '`' && c == '{' {
                    open = true;
                }
                if !open {
                    word.push(c);
                }
            }
            rest = &after[end..];
            if open || rest.trim_start().starts_with("..") {
                if !word.is_empty() {
                    self.begins.push(word);
                }
            } else {
                self.whole.insert(word);
            }
        }
    }

    fn name(&self, i: &Item) -> bool {
        fn ends(w: &str) -> &str {
            w.rsplit('/').next().unwrap_or(w)
        }
        self.whole.contains(&i.name)
            || i.files.iter().any(|f| self.whole.contains(ends(&f.0)))
            || self
                .whole
                .iter()
                .any(|w| w.contains('/') && ends(w) == i.name)
            || self.begins.iter().any(|b| {
                i.name.starts_with(ends(b)) && !ends(b).is_empty()
                    || b.ends_with('/') && b.trim_end_matches('/') == singular(i.folder)
            })
    }
}

/// Models that are characters are called `character/NAME`.
fn singular(folder: &str) -> &str {
    folder.strip_suffix('s').unwrap_or(folder)
}

/// The ready-made skins, charms and voices, with their text.
fn worn() -> Vec<(&'static str, &'static str)> {
    use crate::kept::Kept;
    [
        crate::arms::skin::Skin::ready(),
        crate::arms::charm::Charm::ready(),
        crate::voice::Voice::ready(),
    ]
    .concat()
}

/// Everything that the start scene leads to. A file belongs to a game when its name stands in something else that does.
pub fn parts(root: &Path, p: &Project) -> Result<Parts, String> {
    let all = items(root);
    let scene = |n: &str| all.iter().any(|i| i.folder == "scenes" && i.name == n);
    if !scene(&p.start) {
        return Err(format!(
            "the scene '{}' isn't saved yet, so a game can't begin with it",
            p.start
        ));
    }
    let mut out = Parts::default();
    let mut words = Words::default();
    words.whole.insert(p.start.clone());
    let mut taken = vec![p.everything; all.len()];
    let mut read = vec![false; all.len()];
    // The ready-made scripts are in the program, but they can name things of the project.
    let mut ready: BTreeSet<&str> = crate::ready::ALL.iter().map(|r| r.name).collect();
    let mut worn = worn();
    loop {
        for (i, t) in all.iter().zip(&mut taken) {
            let first = i.folder == "scenes" && i.name == p.start;
            // A sound with the name of one of ours takes its place everywhere.
            let ours = i.folder == "sounds"
                && (crate::sound::info(&i.name).is_some()
                    || crate::studio::ready(&i.name).is_some());
            *t |= first || ours || words.name(i);
        }
        let mut more = false;
        for (n, i) in all.iter().enumerate().filter(|(n, _)| taken[*n]) {
            if std::mem::replace(&mut read[n], true) {
                continue;
            }
            more = true;
            // What a model is made of is only about itself.
            for (f, size) in i
                .files
                .iter()
                .filter(|(_, size)| i.folder != "models" && *size < LARGEST_TEXT)
            {
                let text =
                    || std::fs::read_to_string(root.join(f)).map_err(|e| format!("{f}: {e}"));
                if f.ends_with(".json") {
                    let _ = size;
                    words.json(&serde_json::from_str(&text()?).map_err(|e| format!("{f}: {e}"))?);
                } else if f.ends_with(".luau") {
                    words.script(&text()?);
                }
            }
        }
        let used: Vec<&str> = ready
            .iter()
            .copied()
            .filter(|r| words.whole.contains(*r))
            .collect();
        for r in used {
            ready.remove(r);
            more = true;
            if let Some(r) = crate::ready::find(r) {
                words.script(r.source);
            }
        }
        // What weapons wear is in the program too, and can name effects, badges and sounds of the project.
        let used: Vec<_> = worn
            .iter()
            .copied()
            .filter(|r| words.whole.contains(r.0))
            .collect();
        worn.retain(|r| !words.whole.contains(r.0));
        for (_, text) in used {
            more = true;
            words.json(&serde_json::from_str(text).unwrap_or_default());
        }
        if !more {
            break;
        }
    }
    for (i, _) in all.iter().zip(&taken).filter(|(_, t)| **t) {
        if i.folder == "scenes" {
            out.scenes.push(i.name.clone());
        }
        for (f, size) in &i.files {
            out.bytes += size;
            out.files.push(f.clone());
        }
    }
    for f in FILES.iter().filter(|f| **f != SETTINGS) {
        if let Ok(m) = std::fs::metadata(root.join(f)) {
            out.bytes += m.len();
            out.files.push((*f).into());
        }
    }
    missing(root, &out.scenes, &all, &mut out.notes);
    Ok(out)
}

/// What the scenes of a game ask for and the project doesn't have.
fn missing(root: &Path, scenes: &[String], all: &[Item], notes: &mut Vec<String>) {
    let has = |folder: &str, n: &str| all.iter().any(|i| i.folder == folder && i.name == n);
    let mut gone = BTreeSet::new();
    for s in scenes {
        let scene = match crate::scene::Scene::load(&root.join("scenes").join(format!("{s}.json")))
        {
            Ok(s) => s,
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        for name in scene
            .scripts
            .iter()
            .chain(scene.objects.iter().filter_map(|o| o.script.as_ref()))
        {
            if !has("scripts", name) && crate::ready::find(name).is_none() {
                gone.insert(format!("the script {name}"));
            }
        }
        let worn = worn();
        for o in scene
            .objects
            .iter()
            .filter(|o| o.script.as_deref() == Some(crate::arms::SCRIPT))
        {
            let op = o.data.get("weapons").and_then(Value::as_array);
            for (what, folder) in [("skin", "skins"), ("charm", "charms"), ("voice", "voices")] {
                for name in op
                    .into_iter()
                    .flatten()
                    .filter_map(|w| w[what].as_str())
                    .chain(o.data.get(what).and_then(Value::as_str))
                {
                    if !name.is_empty() && !has(folder, name) && !worn.iter().any(|w| w.0 == name) {
                        gone.insert(format!("the {what} {name}"));
                    }
                }
            }
        }
        for name in scene.objects.iter().filter_map(|o| o.model.as_ref()) {
            let known = match name.strip_prefix(crate::character::PREFIX) {
                Some(n) => has("characters", n) || crate::foes::look(name).is_some(),
                None => {
                    name.starts_with(crate::kit::PREFIX)
                        || crate::arms::is(name)
                        || has("models", name)
                }
            };
            if !known {
                gone.insert(format!("the model {name}"));
            }
        }
    }
    if !gone.is_empty() {
        let all: Vec<_> = gone.iter().take(4).cloned().collect();
        let more = if gone.len() > 4 {
            format!(" and {} more", gone.len() - 4)
        } else {
            String::new()
        };
        notes.push(format!(
            "The project doesn't have {}{more}, so the game won't either",
            all.join(", ")
        ));
    }
}

// Making the program.

/// What an export has made.
#[derive(Clone, Debug, Serialize)]
pub struct Made {
    pub program: PathBuf,
    pub folder: PathBuf,
    pub zip: Option<PathBuf>,
    pub megabytes: f64,
    pub files: usize,
    pub scenes: Vec<String>,
    pub notes: Vec<String>,
}

/// Where the last export of this project is, if there was one.
pub fn made(root: &Path, p: &Project) -> Option<PathBuf> {
    Some(
        root.join(OUT)
            .join(&p.program)
            .join(format!("{}.exe", p.program)),
    )
    .filter(|f| f.is_file())
}

/// Make the game. `from` is this program, and `done` goes from 0 to 1000.
pub fn export(root: &Path, p: &Project, from: &Path, done: &AtomicU32) -> Result<Made, String> {
    p.check()?;
    let mut p = p.clone();
    if p.id.is_empty() {
        p.id = file_name(&p.name);
    }
    let parts = parts(root, &p)?;
    let folder = root.join(OUT).join(&p.program);
    let data = folder.join(BESIDE);
    let show = |f: &Path| {
        let f = f.display().to_string();
        move |e: std::io::Error| format!("{f}: {e}")
    };
    std::fs::create_dir_all(&folder).map_err(show(&folder))?;
    let file = format!("{}.exe", p.program);
    let bytes = std::fs::read(from).map_err(show(from))?;
    let about = program::About {
        name: p.name.clone(),
        file: file.clone(),
        maker: p.maker.clone(),
        version: p.version.clone(),
    };
    let mut b = program::dress(&bytes, &icon(root, &p)?, &about)?;
    drop(bytes);
    done.store(60, Relaxed);

    let settings = serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?;
    let step = |n: usize| done.store(60 + (n * 800 / parts.files.len().max(1)) as u32, Relaxed);
    let read = |f: &str| std::fs::read(root.join(f)).map_err(|e| format!("{f}: {e}"));
    let mut all = vec![];
    if p.form == Form::OneFile {
        pack_file(&mut all, SETTINGS, &settings)?;
        for (n, f) in parts.files.iter().enumerate() {
            pack_file(&mut all, f, &read(f)?)?;
            step(n);
        }
    }
    b.extend(MARK);
    b.extend((all.len() as u64).to_le_bytes());
    let mut sum = flate2::Crc::new();
    sum.update(&all);
    b.extend((sum.sum() as u64).to_le_bytes());
    b.append(&mut all);

    // Beside the old one first, so that a game that is still open or a full disk never leaves half a program.
    let exe = folder.join(&file);
    let new = folder.join(format!("{}.new", p.program));
    std::fs::write(&new, &b).map_err(show(&new))?;
    if cfg!(unix) {
        let _ = std::fs::set_permissions(
            &new,
            std::fs::metadata(from).map_err(show(from))?.permissions(),
        );
    }
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::remove_file(&new);
        return Err(format!(
            "{file} can't be replaced. Is the game still open? ({e})"
        ));
    }
    // Only ever a folder that was made here.
    if data.join(SETTINGS).is_file() {
        std::fs::remove_dir_all(&data).map_err(|e| {
            format!("the files of the last export can't be replaced. Is the game still open? ({e})")
        })?;
    }
    let mut inside = vec![(file.clone(), exe.clone())];
    if p.form == Form::Folder {
        for (n, f) in parts.files.iter().enumerate() {
            let to = data.join(f);
            std::fs::create_dir_all(to.parent().unwrap_or(&data)).map_err(show(&data))?;
            std::fs::copy(root.join(f), &to).map_err(show(&to))?;
            inside.push((format!("{BESIDE}/{f}"), to));
            step(n);
        }
        // Last, because with it the folder is a game.
        std::fs::create_dir_all(&data)
            .and_then(|_| std::fs::write(data.join(SETTINGS), &settings))
            .map_err(show(&data))?;
        inside.push((format!("{BESIDE}/{SETTINGS}"), data.join(SETTINGS)));
    }
    // NVIDIA's part is a file of its own, which has to stand beside the program.
    if let Some(dlss) = from
        .parent()
        .map(|f| f.join("nvngx_dlss.dll"))
        .filter(|f| crate::dlss::BUILT_IN && f.is_file())
    {
        let to = folder.join("nvngx_dlss.dll");
        std::fs::copy(&dlss, &to).map_err(show(&to))?;
        inside.push(("nvngx_dlss.dll".into(), to));
    }
    done.store(880, Relaxed);
    let size: u64 = inside
        .iter()
        .filter_map(|f| f.1.metadata().ok())
        .map(|m| m.len())
        .sum();
    let zip = folder.with_file_name(format!("{}.zip", p.program));
    if p.zip {
        write_zip(&zip, &p.program, &inside)?;
    }
    done.store(1000, Relaxed);
    Ok(Made {
        program: exe,
        folder,
        zip: p.zip.then_some(zip),
        megabytes: (size as f64 / 100_000.0).round() / 10.0,
        files: parts.files.len(),
        scenes: parts.scenes,
        notes: parts.notes,
    })
}

fn squeeze(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    DeflateEncoder::new(bytes, Compression::new(6))
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// One file in the pack: the length of its name, of itself and of what follows, its name, and its squeezed bytes.
fn pack_file(out: &mut Vec<u8>, name: &str, bytes: &[u8]) -> Result<(), String> {
    let small = squeeze(bytes)?;
    for n in [name.len(), bytes.len(), small.len()] {
        out.extend((n as u64).to_le_bytes());
    }
    out.extend(name.as_bytes());
    out.extend(small);
    Ok(())
}

fn unpack(mut pack: &[u8], to: &Path) -> Result<(), String> {
    let broken = || "the files of this game are damaged. Download it again".to_string();
    while !pack.is_empty() {
        let mut take = |n: usize| -> Result<&[u8], String> {
            let (a, b) = pack.split_at_checked(n).ok_or_else(broken)?;
            pack = b;
            Ok(a)
        };
        let mut number =
            || take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()) as usize);
        let (name, size, small) = (number()?, number()?, number()?);
        let name = std::str::from_utf8(take(name)?).map_err(|_| broken())?;
        let bytes = take(small)?;
        // Never outside of the folder, whatever somebody has done to the file.
        if name
            .split('/')
            .any(|p| p.is_empty() || p == ".." || p == "." || p.contains(['\\', ':']))
        {
            return Err(broken());
        }
        let file = to.join(name);
        std::fs::create_dir_all(file.parent().unwrap_or(to)).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(size.min(1 << 28));
        DeflateDecoder::new(bytes)
            .take(size as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|_| broken())?;
        if out.len() != size {
            return Err(broken());
        }
        std::fs::write(&file, out).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}

/// An ordinary zip file with everything in one folder.
fn write_zip(to: &Path, folder: &str, files: &[(String, PathBuf)]) -> Result<(), String> {
    let show = |e: std::io::Error| format!("{}: {e}", to.display());
    let mut out = std::io::BufWriter::new(std::fs::File::create(to).map_err(show)?);
    let (mut at, mut list) = (0u64, vec![]);
    for (name, file) in files {
        let bytes = std::fs::read(file).map_err(show)?;
        let small = squeeze(&bytes)?;
        let mut sum = flate2::Crc::new();
        sum.update(&bytes);
        let name = format!("{folder}/{name}");
        if at + small.len() as u64 > u32::MAX as u64 || bytes.len() as u64 > u32::MAX as u64 {
            return Err("the game is too large for a zip file. Send its folder instead".into());
        }
        // Version, names in UTF-8, deflate, and a day, because a zip file needs one.
        let mut head = vec![];
        for v in [20u16, 0x800, 8, 0, 0x5c21] {
            head.extend(v.to_le_bytes());
        }
        for v in [sum.sum(), small.len() as u32, bytes.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.write_all(b"PK\x03\x04")
            .and_then(|_| out.write_all(&head))
            .and_then(|_| out.write_all(name.as_bytes()))
            .and_then(|_| out.write_all(&small))
            .map_err(show)?;
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend((at as u32).to_le_bytes());
        list.extend(name.as_bytes());
        at += 4 + head.len() as u64 + name.len() as u64 + small.len() as u64;
    }
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
    end.extend([(files.len() as u16).to_le_bytes(); 2].concat());
    end.extend((list.len() as u32).to_le_bytes());
    end.extend((at as u32).to_le_bytes());
    end.extend([0, 0]);
    out.write_all(&list)
        .and_then(|_| out.write_all(&end))
        .and_then(|_| out.flush())
        .map_err(show)
}

// Being a game.

/// This program as players have it.
#[derive(Clone, Debug)]
pub struct Shipped {
    pub project: Project,
    pub root: PathBuf,
}

/// If this program is an exported game, what it is and where its files are.
pub fn find() -> Option<Result<Shipped, String>> {
    shipped(&std::env::current_exe().ok()?)
}

fn shipped(exe: &Path) -> Option<Result<Shipped, String>> {
    let mut f = std::fs::File::open(exe).ok()?;
    let all = f.metadata().ok()?.len() as usize;
    let mut head = vec![0; all.min(4096)];
    f.read_exact(&mut head).ok()?;
    let length = program::length(&head)?;
    let mut behind = vec![];
    f.seek(SeekFrom::Start(length as u64)).ok()?;
    Read::by_ref(&mut f)
        .take(MARK.len() as u64 + 16)
        .read_to_end(&mut behind)
        .ok()?;
    let pack = program::pack(length, all, &behind, MARK);
    if pack.is_none() && !behind.starts_with(MARK) {
        return None;
    }
    Some((|| {
        let pack = pack.ok_or("a part of this game is missing. Download it again")?;
        let root = if pack.is_empty() {
            exe.parent().unwrap_or(Path::new("")).join(BESIDE)
        } else {
            // Two games may have the same name, so each is known by what is in it.
            let sum = behind[MARK.len() + 8..]
                .iter()
                .rev()
                .fold(0u64, |n, b| n << 8 | *b as u64);
            let mark = format!("{:08x}{:08x}", sum as u32, pack.len() as u32);
            at_home(
                &mark,
                &exe.file_stem().unwrap_or_default().to_string_lossy(),
                || {
                    let mut bytes = vec![0; pack.len()];
                    f.seek(SeekFrom::Start(pack.start as u64))
                        .and_then(|_| f.read_exact(&mut bytes))
                        .map_err(|e| e.to_string())?;
                    Ok(bytes)
                },
            )?
        };
        let project = Project::load(&root)?.ok_or(format!(
            "the folder '{BESIDE}' has to stay beside the program. Without it there is no game"
        ))?;
        Ok(Shipped { project, root })
    })())
}

/// Where Windows lets every program keep files that can be made again.
fn cache() -> Option<PathBuf> {
    let of = |k: &str| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        of("LOCALAPPDATA")
    } else {
        of("XDG_CACHE_HOME").or_else(|| std::env::home_dir().map(|h| h.join(".cache")))
    }
}

/// The files of a game that is one file, as they lie on this PC. The first start puts them there, and a new version replaces them.
fn at_home(
    mark: &str,
    name: &str,
    pack: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<PathBuf, String> {
    let games = cache()
        .ok_or("this PC has no folder for its user")?
        .join("Railshot games");
    let (folder, whole) = (
        games.join(format!("{name}-{mark}")),
        format!("{mark} complete"),
    );
    let note = folder.join(".complete");
    if std::fs::read_to_string(&note).is_ok_and(|t| t == whole) {
        return Ok(folder);
    }
    let fresh = games.join(format!("{name}-{mark}.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| format!("{}: {e}", fresh.display()))?;
    let done = pack()
        .and_then(|p| unpack(&p, &fresh))
        .and_then(|_| std::fs::write(fresh.join(".complete"), &whole).map_err(|e| e.to_string()));
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&folder);
    if std::fs::rename(&fresh, &folder).is_err() {
        // Another start of the same game was faster, or something looks at the files right now.
        let other = std::fs::read_to_string(&note).is_ok_and(|t| t == whole);
        if !other {
            return Ok(fresh);
        }
        let _ = std::fs::remove_dir_all(&fresh);
    }
    // Older versions of this game are of no use any more. What is in use can't be removed on Windows, and stays until the next time.
    for e in std::fs::read_dir(&games).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let older = n
            .strip_prefix(name)
            .and_then(|r| r.strip_prefix('-'))
            .is_some_and(|r| {
                r.len() == 16 && r.bytes().all(|b| b.is_ascii_hexdigit()) && r != mark
            });
        if older && e.path().join(".complete").is_file() {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    Ok(folder)
}

/// Tell the player what stopped the game. There is no console to read it in.
pub fn complain(name: &str, words: &str) {
    eprintln!("{words}");
    #[cfg(windows)]
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(name)
        .set_description(words)
        .show();
    #[cfg(not(windows))]
    let _ = name;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let f =
                std::env::temp_dir().join(format!("railshot-ship-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&f);
            std::fs::create_dir_all(&f).unwrap();
            Self(f)
        }
        fn write(&self, file: &str, text: &str) {
            let f = self.0.join(file);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scene(name: &str, scripts: &[&str], models: &[&str]) -> String {
        let objects: Vec<_> = models
            .iter()
            .enumerate()
            .map(|(i, m)| crate::scene::Object {
                id: i as u32 + 1,
                name: format!("{name} {i}"),
                shape: crate::scene::Shape::Model,
                model: Some(m.to_string()),
                ..Default::default()
            })
            .collect();
        let s = crate::scene::Scene {
            name: name.into(),
            scripts: scripts.iter().map(|s| s.to_string()).collect(),
            objects,
            ..Default::default()
        };
        serde_json::to_string(&s).unwrap()
    }

    /// A project with two levels that belong together and one that has nothing to do with them.
    fn project(name: &str) -> Folder {
        let f = Folder::new(name);
        f.write(
            "scenes/one.json",
            &scene("One", &["door"], &["tree", "character/rin"]),
        );
        f.write("scenes/level-2.json", &scene("Two", &["ending"], &["rock"]));
        f.write("scenes/level-3.json", &scene("Three", &[], &[]));
        f.write("scenes/other.json", &scene("Other", &[], &["lamp"]));
        f.write("scenes/one-unsaved.json", "{}");
        f.write(
            "scripts/door.luau",
            "-- don't go to \"other\"\nlocal n = 2\nload_scene('level-' .. n)",
        );
        f.write(
            "scripts/ending.luau",
            "sound(`bell{n}`) texts.show('It\\'s \"over\"') effect('boom', vec(0, 0, 0))",
        );
        f.write("scripts/unused.luau", "sound('horn')");
        for m in ["tree/model.bin", "tree/bark.png", "rock.json", "lamp.json"] {
            f.write(&format!("models/{m}"), "{}");
        }
        f.write("characters/rin.json", "{}");
        f.write("characters/bob.json", "{}");
        for s in ["bell1.wav", "bell2.wav", "horn.wav"] {
            f.write(&format!("sounds/{s}"), "sound");
        }
        for e in ["boom", "unseen"] {
            f.write(&format!("effects/{e}.json"), "{}");
        }
        f.write("reports/bench.json", "{}");
        f.write("style.json", "{}");
        f
    }

    fn start() -> Project {
        Project {
            name: "One".into(),
            program: "One".into(),
            start: "one".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_game_takes_what_its_start_leads_to() {
        let f = project("parts");
        let p = parts(&f.0, &start()).unwrap();
        assert_eq!(p.scenes, ["level-2", "level-3", "one"]);
        let mut files = p.files.clone();
        files.sort();
        assert_eq!(
            files,
            [
                "characters/rin.json",
                "effects/boom.json",
                "models/rock.json",
                "models/tree/bark.png",
                "models/tree/model.bin",
                "scenes/level-2.json",
                "scenes/level-3.json",
                "scenes/one.json",
                "scripts/door.luau",
                "scripts/ending.luau",
                "sounds/bell1.wav",
                "sounds/bell2.wav",
                "style.json",
            ]
        );
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        let all = parts(
            &f.0,
            &Project {
                everything: true,
                ..start()
            },
        )
        .unwrap();
        assert!(
            all.scenes.contains(&"other".to_string()) && all.files.len() == 19,
            "{:?}",
            all.files
        );
        assert!(
            !all.files
                .iter()
                .any(|f| f.contains("unsaved") || f.contains("reports"))
        );
        std::fs::remove_file(f.0.join("models/rock.json")).unwrap();
        assert!(parts(&f.0, &start()).unwrap().notes[0].contains("the model rock"));
        assert!(
            parts(
                &f.0,
                &Project {
                    start: "nowhere".into(),
                    ..start()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn what_weapons_wear_comes_along() {
        let f = Folder::new("worn");
        let gun = |skin: &str| {
            format!(
                r#"{{"name": "one", "objects": [{{"id": 1, "name": "weapons", "script": "gun", "data": {{"weapons": [{{"name": "rifle", "skin": "{skin}", "charm": "my-cat"}}], "voice": "me"}}}}]}}"#
            )
        };
        f.write("scenes/one.json", &gun("mine"));
        f.write(
            "skins/mine.json",
            r#"{"banner": "sun", "moments": {"look": {"cues": [{"effect": "sparkle"}]}}}"#,
        );
        f.write(
            "voices/me.json",
            r#"{"lines": {"look": [{"sound": "hello"}]}}"#,
        );
        for n in [
            "skins/other",
            "charms/my-cat",
            "charms/my-dog",
            "badges/sun-1",
            "badges/sun-last",
            "badges/moon-1",
            "badges/ember-1",
            "effects/sparkle",
            "effects/ember-vein-burst",
        ] {
            f.write(&format!("{n}.json"), "{}");
        }
        f.write("sounds/hello.wav", "sound");
        let files = |p: Parts| {
            p.files
                .into_iter()
                .filter(|f| !f.starts_with("scenes"))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let p = parts(&f.0, &start()).unwrap();
        assert!(p.notes.is_empty(), "{:?}", p.notes);
        assert_eq!(
            files(p),
            "badges/sun-1.json badges/sun-last.json charms/my-cat.json effects/sparkle.json skins/mine.json sounds/hello.wav voices/me.json"
        );
        // A ready skin names an effect that this project has its own way of.
        f.write("scenes/one.json", &gun("ember-vein"));
        assert_eq!(
            files(parts(&f.0, &start()).unwrap()),
            "badges/ember-1.json charms/my-cat.json effects/ember-vein-burst.json sounds/hello.wav voices/me.json"
        );
        f.write("scenes/one.json", &gun("gone"));
        assert!(parts(&f.0, &start()).unwrap().notes[0].contains("the skin gone"));
    }

    #[test]
    fn names_that_windows_refuses_are_refused_here() {
        for bad in ["", "a/b", "what?", "con", "COM1.x", "end.", " x", "a\nb"] {
            assert!(
                Project {
                    program: bad.into(),
                    ..start()
                }
                .check()
                .is_err(),
                "{bad:?}"
            );
        }
        for (words, name) in [
            ("Moon: Part 2", "Moon Part 2"),
            ("???", "My game"),
            ("Röd måne...", "Röd måne"),
            ("nul", "My game"),
        ] {
            assert_eq!(file_name(words), name);
            Project {
                program: file_name(words),
                ..start()
            }
            .check()
            .unwrap();
        }
        for bad in ["", "1.x", "1.2.3.4.5", "70000"] {
            assert!(
                Project {
                    version: bad.into(),
                    ..start()
                }
                .check()
                .is_err(),
                "{bad}"
            );
        }
        assert!(serde_json::from_str::<Project>(r#"{"nmae": "x"}"#).is_err());
    }

    #[test]
    fn the_folder_for_saves_keeps_its_name() {
        let f = Folder::new("id");
        let mut p = Project::of(&f.0, "First name", "one").unwrap();
        p.save(&f.0).unwrap();
        p.name = "Second name".into();
        p.save(&f.0).unwrap();
        let p = Project::load(&f.0).unwrap().unwrap();
        assert_eq!(
            (&*p.name, &*p.id, &*p.program, &*p.start),
            ("Second name", "First name", "First name", "one")
        );
    }

    #[test]
    fn icons_become_square() {
        let f = Folder::new("icon");
        keep_icon(
            &f.0,
            image::RgbaImage::from_fn(300, 100, |x, _| {
                image::Rgba([(x >= 100 && x < 200) as u8 * 255, 0, 0, 255])
            }),
        )
        .unwrap();
        let i = icon(&f.0, &start()).unwrap();
        assert_eq!(
            (i.dimensions(), i.get_pixel(20, 128)[0]),
            ((256, 256), 255),
            "the middle of a wide picture"
        );
        drop_icon(&f.0).unwrap();
        let i = icon(&f.0, &start()).unwrap();
        assert!(i.get_pixel(0, 0)[3] == 0 && i.get_pixel(128, 20)[3] == 255);
        assert!(keep_icon_file(&f.0, &f.0.join("no.png")).is_err());
    }

    #[test]
    fn a_game_finds_its_files_again_in_both_forms() {
        let f = project("export");
        // Something that is long enough to be a program of Linux.
        let mut elf = vec![0u8; 200];
        elf[..5].copy_from_slice(b"\x7fELF\x02");
        elf[40] = 200;
        let from = f.0.join("engine");
        std::fs::write(&from, &elf).unwrap();
        assert!(shipped(&from).is_none(), "the engine itself is no game");
        let made = export(
            &f.0,
            &Project {
                zip: true,
                ..start()
            },
            &from,
            &AtomicU32::new(0),
        )
        .unwrap();
        let bytes = std::fs::read(&made.program).unwrap();
        let pack = program::pack(200, bytes.len(), &bytes[200..], MARK).unwrap();
        let to = f.0.join("out");
        unpack(&bytes[pack], &to).unwrap();
        for file in [
            "scenes/one.json",
            "models/tree/bark.png",
            "scripts/door.luau",
        ] {
            assert_eq!(
                std::fs::read(to.join(file)).unwrap(),
                std::fs::read(f.0.join(file)).unwrap()
            );
        }
        assert_eq!(Project::load(&to).unwrap().unwrap().id, "One");
        assert!(!made.folder.join(BESIDE).exists());
        let zip = std::fs::read(made.zip.unwrap()).unwrap();
        assert!(zip.starts_with(b"PK\x03\x04") && zip.windows(11).any(|w| w == b"One/One.exe"));

        let made = export(
            &f.0,
            &Project {
                form: Form::Folder,
                ..start()
            },
            &from,
            &AtomicU32::new(0),
        )
        .unwrap();
        let found = shipped(&made.program).unwrap().unwrap();
        assert_eq!(
            (found.root, &*found.project.name),
            (made.folder.join(BESIDE), "One")
        );
        // Back to one file: nothing of the other form stays.
        export(&f.0, &start(), &from, &AtomicU32::new(0)).unwrap();
        assert!(!made.folder.join(BESIDE).exists());
        // Half a download says so instead of showing the editor.
        std::fs::write(&from, &bytes[..bytes.len() - 9]).unwrap();
        assert!(shipped(&from).unwrap().unwrap_err().contains("Download"));
    }

    #[test]
    fn nothing_is_unpacked_outside_of_its_folder() {
        let f = Folder::new("outside");
        for bad in ["../a", "a/../../b", "/a", "C:/a", "a\\b"] {
            let mut pack = vec![];
            pack_file(&mut pack, bad, b"x").unwrap();
            assert!(unpack(&pack, &f.0.join("in")).is_err(), "{bad}");
        }
    }
}

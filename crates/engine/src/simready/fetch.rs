//! Fetching assets and their small pictures. Only from Hugging Face, only the files that a package names, and each is checked.

use super::{Fits, Item, PREFIX, SOURCE, Source, all, fits, folder, licence, models};
use crate::assets::{Library, Model, Reading};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const PACKAGE: &str = "com.nvidia.simready.packaging.json";
const LIST: &str = ".metadata/com.nvidia.simready.packaging.bom.json";
const ROOTS: &str = ".metadata/com.nvidia.simready.root_usds.json";
/// More than any asset for a game should need.
const LARGEST: u64 = 4_000_000_000;
/// Packages stay for a while, so that another level of detail doesn't fetch them again.
const KEEP: u64 = 6_000_000_000;
const BUSY: &str = "Hugging Face has too much to do right now. Try it again in a few minutes";
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "tga", "tif", "tiff", "webp", "bmp"];

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Asking,
    /// Bytes that are here, and all.
    Fetching(u64, u64),
    Reading,
}

impl Step {
    pub fn words(&self) -> String {
        match self {
            Self::Asking => "Looking at its package".into(),
            Self::Fetching(got, of) => format!("Downloading {} of {} MB", got.div_ceil(1_000_000).min(of.div_ceil(1_000_000)), of.div_ceil(1_000_000)),
            Self::Reading => "Making it ready for games".into(),
        }
    }
    pub fn part(&self) -> f32 {
        match self {
            Self::Asking => 0.02,
            Self::Fetching(got, of) => 0.04 + 0.8 * (*got as f32 / (*of).max(1) as f32).min(1.0),
            Self::Reading => 0.9,
        }
    }
}

/// An asset that has arrived.
#[derive(Clone, Debug)]
pub struct Got {
    /// Under this name it can be shown.
    pub model: String,
    pub source: Source,
}

#[derive(Default)]
struct State {
    step: AtomicU8,
    got: AtomicU64,
    of: AtomicU64,
    stop: AtomicBool,
}

pub struct Job {
    pub item: usize,
    pub full: bool,
    state: Arc<State>,
    hear: mpsc::Receiver<Result<(Got, Model), String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.state.stop.store(true, Relaxed);
    }
}

impl Job {
    pub fn start(item: usize, full: bool) -> Self {
        let state = Arc::new(State::default());
        let (tell, hear) = mpsc::channel();
        let s = state.clone();
        std::thread::spawn(move || {
            let _ = tell.send(bring(&all()[item], full, &s));
        });
        Self { item, full, state, hear }
    }
    pub fn step(&self) -> Step {
        match self.state.step.load(Relaxed) {
            0 => Step::Asking,
            1 => Step::Fetching(self.state.got.load(Relaxed), self.state.of.load(Relaxed)),
            _ => Step::Reading,
        }
    }
    pub fn done(&mut self) -> Option<Result<(Got, Model), String>> {
        match self.hear.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("this asset could not be read. Its file is unusual".into())),
        }
    }
}

/// A folder in place of Hugging Face, with the assets under their ids. For tests and for trying the page without the internet.
fn stand_in() -> Option<PathBuf> {
    std::env::var_os("RAILSHOT_SIMREADY_FOLDER").map(PathBuf::from).filter(|f| f.is_dir())
}

struct Want {
    item: &'static Item,
    file: String,
    to: PathBuf,
}

/// Characters that an address can't have as they are.
fn escaped(path: &str) -> String {
    path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Fetch several files at once. What doesn't exist there is simply not here afterwards.
fn fetch(all: &[Want], most: u64, seconds: u32, stop: &AtomicBool, mut each: impl FnMut()) -> Result<(), String> {
    for w in all {
        std::fs::create_dir_all(w.to.parent().unwrap_or(&w.to)).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&w.to);
    }
    if let Some(f) = stand_in() {
        for w in all {
            let _ = std::fs::copy(f.join(w.item.id()).join(&w.file), &w.to);
            each();
        }
        return Ok(());
    }
    // Tests never go on the internet.
    if cfg!(test) {
        return Err("Hugging Face can't be reached right now".into());
    }
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let list: String = all.iter().map(|w| format!("url = {}\noutput = {}\n", quoted(&format!("{}{}", w.item.base(), escaped(&w.file))), quoted(&w.to.display().to_string()))).collect();
    let mut c = Command::new(railshot_front::update::curl());
    c.args(["--fail", "--silent", "--show-error", "--location", "--max-redirs", "5", "--proto", "=https", "--proto-redir", "=https", "--globoff"]);
    c.args(["--parallel", "--parallel-max", "8", "--retry", "2", "--retry-max-time", "30", "--connect-timeout", "20", "--max-time", &seconds.to_string(), "--max-filesize", &most.to_string()]);
    c.args(["--user-agent", "Railshot", "--write-out", "%{http_code}\n", "--config", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = railshot_front::pc::quiet(&mut c).spawn().map_err(|e| format!("curl could not be started: {e}"))?;
    child.stdin.take().ok_or("curl doesn't listen")?.write_all(list.as_bytes()).map_err(|e| e.to_string())?;
    // Read along, or a long list of complaints would fill its pipe and stop it.
    let said = child.stderr.take().map(|e| std::thread::spawn(move || { let mut s = String::new(); let _ = e.take(100_000).read_to_string(&mut s); s }));
    let codes = child.stdout.take().map(|o| std::thread::spawn(move || { let mut s = String::new(); let _ = o.take(1_000_000).read_to_string(&mut s); s }));
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if stop.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".into());
        }
        each();
        std::thread::sleep(Duration::from_millis(80));
    };
    each();
    if codes.and_then(|c| c.join().ok()).is_some_and(|c| c.lines().any(|l| l == "429")) {
        return Err(BUSY.into());
    }
    match status.code() {
        Some(0 | 22 | 56) => Ok(()),
        Some(5..=7 | 28 | 35) => Err("Hugging Face can't be reached right now".into()),
        Some(63) => Err("one of its files is larger than it should be".into()),
        _ => Err(said.and_then(|s| s.join().ok()).and_then(|s| s.lines().last().map(String::from)).unwrap_or_else(|| "the download stopped".into())),
    }
}

/// Small pictures, each told about as it is here.
pub fn pictures(some: &[usize], tell: &mpsc::Sender<(usize, Option<PathBuf>)>) {
    let place = folder().join("pictures");
    let wants: Vec<Want> = some.iter().map(|i| {
        let item = &all()[*i];
        Want { item, file: item.picture.into(), to: place.join(format!("{}.part", item.key())) }
    }).collect();
    // So many in so short a time are too many for it. They come a little later.
    for _ in 0..4 {
        match fetch(&wants, 4_000_000, 60, &AtomicBool::new(false), || {}) {
            Err(e) if e == BUSY => std::thread::sleep(Duration::from_secs(45)),
            _ => break,
        }
    }
    for (i, w) in some.iter().zip(&wants) {
        let file = w.to.with_extension("png");
        // Half a picture, or a page that says something else, is no picture.
        let fine = image::ImageReader::open(&w.to).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.decode().ok()).is_some();
        let fine = fine && std::fs::rename(&w.to, &file).is_ok();
        let _ = std::fs::remove_file(&w.to);
        let _ = tell.send((*i, fine.then_some(file)));
    }
}

struct Part {
    path: String,
    size: u64,
    sha256: Option<String>,
}

fn ending(path: &str) -> String {
    path.rsplit_once('.').map_or(String::new(), |e| e.1.to_lowercase())
}

/// The files of a package that the engine can use.
fn parts(list: &Value) -> Result<Vec<Part>, String> {
    let mut out = vec![];
    for i in list["items"].as_array().ok_or("its package has no list of files")? {
        let path = i["relative_path"].as_str().unwrap_or("").trim_start_matches("./").to_string();
        if path.split('/').any(|p| p.is_empty() || p == "..") {
            return Err(format!("its package names an odd file: {path}"));
        }
        let low = path.to_lowercase();
        let kind = ending(&low);
        // What the makers worked from, and small pictures, are of no use here.
        let aside = low.split('/').any(|p| p.starts_with('.') || p == "source_assets" || p == "source");
        if aside || !(crate::usd::ENDINGS.contains(&kind.as_str()) || PICTURES.contains(&kind.as_str())) {
            continue;
        }
        if path.contains(['\\', ':', '"']) || path.chars().any(char::is_control) || path.len() > 300 {
            return Err(format!("its package names an odd file: {path}"));
        }
        out.push(Part { path, size: i["size"].as_u64().unwrap_or(0), sha256: i["hash"]["sha256"].as_str().map(|h| h.trim_start_matches("sha256:").to_lowercase()) });
    }
    Ok(out)
}

/// The file to begin with.
fn root(roots: &Value, parts: &[Part]) -> Option<String> {
    fn texts<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::String(s) => out.push(s),
            Value::Array(a) => a.iter().for_each(|v| texts(v, out)),
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                out.push(k);
                texts(v, out);
            }),
            _ => {}
        }
    }
    let usd = |p: &str| crate::usd::ENDINGS.contains(&ending(p).as_str());
    let mut said = vec![];
    texts(roots, &mut said);
    let named = said.into_iter().map(|s| s.trim_start_matches("./")).find(|s| usd(s) && parts.iter().any(|p| p.path == *s));
    // Without a word about it, it is the one that stands highest.
    named.map(String::from).or_else(|| parts.iter().filter(|p| usd(&p.path)).min_by_key(|p| (p.path.matches('/').count(), p.path.len())).map(|p| p.path.clone()))
}

fn right(file: &Path, p: &Part) -> bool {
    std::fs::metadata(file).is_ok_and(|m| m.len() == p.size) && p.sha256.as_ref().is_none_or(|h| railshot_front::update::sha256(file).is_ok_and(|s| s.eq_ignore_ascii_case(h)))
}

/// Which of these aren't here as they should be.
fn missing<'a>(place: &Path, all: &'a [Part]) -> Vec<&'a Part> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
    let mut out: Vec<usize> = std::thread::scope(|t| {
        let each: Vec<_> = (0..workers).map(|_| t.spawn(|| {
            let mut bad = vec![];
            while let Some((i, p)) = { let i = next.fetch_add(1, Relaxed); all.get(i).map(|p| (i, p)) } {
                if !right(&place.join(&p.path), p) {
                    bad.push(i);
                }
            }
            bad
        })).collect();
        each.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    out.sort();
    out.into_iter().map(|i| &all[i]).collect()
}

/// Bring it onto this computer, and nothing more.
pub fn only(i: usize, full: bool) -> Result<(), String> {
    bring(&all()[i], full, &State::default()).map(drop)
}

/// One engine after the other, as they share the folder. The next one then finds everything there.
fn turn(place: &Path, s: &State) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(place.parent().unwrap_or(place)).map_err(|e| e.to_string())?;
    let f = std::fs::File::create(place.with_extension("lock")).map_err(|e| e.to_string())?;
    while let Err(e) = f.try_lock() {
        if let std::fs::TryLockError::Error(e) = e {
            return Err(e.to_string());
        }
        if s.stop.load(Relaxed) {
            return Err("stopped".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(f)
}

fn bring(item: &'static Item, full: bool, s: &State) -> Result<(Got, Model), String> {
    let key = format!("{}{}", item.key(), if full { "-full" } else { "" });
    let name = format!("{PREFIX}{key}");
    let own = models().join(&key);
    let place = folder().join("packages").join(item.key());
    let _turn = turn(&place, s)?;
    if let (Ok(m), Some(source)) = (super::open(&name), Source::read(&own)) {
        return Ok((Got { model: name, source }, m));
    }
    if let Fits::No(why) = fits(item.licence) {
        return Err(why.into());
    }
    let want = |file: &str| Want { item, file: file.into(), to: place.join(file) };
    let read = |file: &str| -> Option<Value> { serde_json::from_slice(&std::fs::read(place.join(file)).ok()?).ok() };
    if read(PACKAGE).is_none() || read(LIST).is_none() {
        fetch(&[want(PACKAGE), want(LIST), want(ROOTS)], 50_000_000, 120, &s.stop, || {})?;
    }
    let package = read(PACKAGE).ok_or("Hugging Face doesn't have this asset any more, or only for people who sign in")?;
    // The package has the last word, whatever the list says.
    let licence_name = package["license"].as_str().unwrap_or("").to_string();
    match fits(&licence_name) {
        Fits::Yes => {}
        Fits::Ask => return Err("Its maker doesn't say what may be done with it, so Railshot leaves it alone".into()),
        Fits::No(why) => return Err(why.into()),
    }
    let all = parts(&read(LIST).ok_or("its package has no list of files")?)?;
    let first = root(&read(ROOTS).unwrap_or(Value::Null), &all).ok_or("there is no 3D model in its package")?;
    let size: u64 = all.iter().map(|p| p.size).sum();
    if size > LARGEST {
        return Err(format!("it is {} GB large, which is too much for a game", size / 1_000_000_000));
    }
    let gone = missing(&place, &all);
    if !gone.is_empty() {
        s.of.store(gone.iter().map(|p| p.size).sum(), Relaxed);
        s.step.store(1, Relaxed);
        let wants: Vec<Want> = gone.iter().map(|p| want(&p.path)).collect();
        fetch(&wants, LARGEST, 7200, &s.stop, || s.got.store(wants.iter().filter_map(|w| w.to.metadata().ok()).map(|m| m.len()).sum(), Relaxed))?;
        if let Some(p) = missing(&place, &all).first() {
            let _ = std::fs::remove_file(place.join(&p.path));
            return Err(format!("{} didn't arrive as it should be. Try it again", p.path));
        }
    }
    s.step.store(2, Relaxed);
    if s.stop.load(Relaxed) {
        return Err("stopped".into());
    }
    let how = if full { Reading { most_triangles: Some(crate::assets::MAX_TRIANGLES), most_pixels: 4096, ..Default::default() } } else { Reading::default() };
    let mut library = Library::default();
    let notes = library.import(&models(), &key, &place.join(first), how)?;
    let model = library.models.pop().ok_or("the model is missing")?.1;
    let (licence, licence_address) = licence(&licence_name);
    let source = Source {
        notes,
        title: item.title.into(), maker: item.maker.into(), licence, licence_address, address: item.page(), id: item.id(), commit: item.commit.into(),
        changed: if full { "Changed: converted for the game engine Railshot" } else { "Changed: converted for the game engine Railshot, with fewer triangles and smaller pictures" }.into(),
    };
    std::fs::write(own.join(SOURCE), serde_json::to_vec_pretty(&source).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    tidy(&place);
    Ok((Got { model: name, source }, model))
}

/// Throw away the packages that were fetched longest ago, once they take too much room.
fn tidy(new: &Path) {
    fn size(f: &Path) -> u64 {
        std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| if e.file_type().is_ok_and(|t| t.is_dir()) { size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
    }
    let mut all: Vec<_> = std::fs::read_dir(folder().join("packages")).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f != new)
        .map(|f| (f.metadata().and_then(|m| m.modified()).ok(), size(&f), f)).collect();
    all.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut sum = size(new);
    for (_, n, f) in all {
        sum += n;
        if sum > KEEP {
            let _ = std::fs::remove_dir_all(f);
        }
    }
}

/// Names of the models that are kept for looking at. For the tests.
#[cfg(test)]
pub fn kept() -> std::collections::HashSet<String> {
    std::fs::read_dir(models()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simready::{Shop, keep};
    use serde_json::json;
    use sha2::{Digest, Sha256};

    fn hex(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn wait(shop: &mut Shop, library: &mut Library) -> Result<Got, String> {
        for _ in 0..600 {
            if let Some((_, r)) = shop.step(library) {
                return r;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("it takes too long")
    }

    /// A stand-in for Hugging Face with one cupboard, whose door and drawer move.
    #[test]
    fn an_asset_arrives_checked_and_with_its_maker() {
        let _ = std::fs::remove_dir_all(folder());
        let away = std::env::temp_dir().join(format!("railshot-hugging-{}", std::process::id()));
        // SAFETY: no other test reads this variable.
        unsafe { std::env::set_var("RAILSHOT_SIMREADY_FOLDER", &away) };
        std::fs::create_dir_all(&away).unwrap();
        let i = all().iter().position(|i| fits(i.licence) != Fits::No("") && i.title.to_lowercase().contains("kettle")).unwrap();
        let place = away.join(all()[i].id());
        std::fs::create_dir_all(place.join("simready_usd")).unwrap();
        std::fs::create_dir_all(place.join(".metadata")).unwrap();
        let usd = crate::usd::tests::CUPBOARD.as_bytes();
        std::fs::write(place.join("simready_usd/cupboard.usda"), usd).unwrap();
        let package = |licence: &str| std::fs::write(place.join(PACKAGE), json!({ "license": licence }).to_string()).unwrap();
        let list = |hash: &str| {
            let items = json!({ "items": [{ "relative_path": "simready_usd/cupboard.usda", "size": usd.len(), "hash": { "sha256": hash } }, { "relative_path": "source_assets/old.usd", "size": 5 }] });
            std::fs::write(place.join(LIST), items.to_string()).unwrap();
        };
        let (mut shop, mut library) = (Shop::default(), Library::default());
        let mut again = |shop: &mut Shop| {
            let _ = std::fs::remove_dir_all(folder());
            shop.begin(i, false);
            wait(shop, &mut library)
        };
        list(&hex(usd));
        package("cc-by-nc-4.0");
        assert!(again(&mut shop).unwrap_err().contains("commercial") && shop.problem.is_some());
        package("cc-by-4.0");
        list(&hex(b"something else"));
        assert!(again(&mut shop).unwrap_err().contains("didn't arrive as it should"));
        assert!(kept().is_empty());
        list(&hex(usd));
        let got = again(&mut shop).unwrap();
        assert!(got.model.starts_with(PREFIX) && got.source.licence == "CC BY 4.0" && got.source.maker == all()[i].maker);
        let at = library.find(&got.model).unwrap();
        assert_eq!(library.models[at].1.rig.as_ref().unwrap().hinges.len(), 2);

        // Into a project, twice, which gives one copy.
        let project = away.join("project");
        let name = keep(&project, i, false).unwrap();
        assert_eq!(keep(&project, i, false).unwrap(), name);
        assert_eq!(std::fs::read_dir(&project).unwrap().count(), 1);
        assert_eq!(Source::read(&project.join(&name)), Some(got.source));
        let mut own = Library::default();
        assert!(own.need(&project, &name).unwrap() && own.models[0].1.rig.is_some());
        // The second time nothing is fetched.
        std::fs::remove_dir_all(&place).unwrap();
        shop.begin(i, false);
        assert!(wait(&mut shop, &mut library).is_ok());
        let _ = std::fs::remove_dir_all(folder());
        let _ = std::fs::remove_dir_all(away);
    }

    #[test]
    fn odd_packages_are_refused() {
        let one = |p: &str| parts(&json!({ "items": [{ "relative_path": p, "size": 1 }] })).map(|p| p.len());
        assert!(one("../../evil.usd").is_err() && one("C:/evil.png").is_err() && one("a\\..\\b.usd").is_err() && one("/etc/x.usd").is_err());
        assert!(one("run.exe") == Ok(0) && one("usd/.thumbs/a.png") == Ok(0) && one("usd/a b.usd") == Ok(1));
        let all = parts(&json!({ "items": [{ "relative_path": "usd/payload/base.usd" }, { "relative_path": "usd/arm.usd" }] })).unwrap();
        assert_eq!(root(&Value::Null, &all).unwrap(), "usd/arm.usd");
        assert_eq!(root(&json!({ "roots": ["usd/payload/base.usd"] }), &all).unwrap(), "usd/payload/base.usd");
        assert_eq!(escaped("a b/ü.png"), "a%20b/%C3%BC.png");
    }
}

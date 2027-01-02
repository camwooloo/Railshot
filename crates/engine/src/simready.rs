//! NVIDIA's reviewed SimReady assets: finding one, fetching it from its maker's own page on Hugging Face, and bringing it into a project.
//!
//! The list in here only has names, licences and addresses. An asset is downloaded when somebody picks it, checked against the
//! SHA-256 that its package names, and made lighter for games. What its licence asks for is written beside the model, and exported games
//! get a `CREDITS.txt` from it. Assets whose licence is not for commercial use are never fetched.

pub mod fetch;
pub mod tools;

use crate::assets::{Library, Model};
use fetch::{Got, Job};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, mpsc};

/// Models that are only looked at, and not yet part of the project.
pub const PREFIX: &str = "simready/";
/// What a model folder says about where it comes from.
pub const SOURCE: &str = "source.json";

/// One asset, as the list has it.
#[derive(Debug)]
pub struct Item {
    pub title: &'static str,
    /// Who made it, as they write their name.
    pub maker: &'static str,
    /// Of Hugging Face, such as `nvidia/simready-assets`.
    pub set: &'static str,
    /// The folder in it.
    pub path: &'static str,
    pub commit: &'static str,
    /// Such as `Residential/Kitchen/Appliances`. Empty for many.
    pub kind: &'static str,
    /// `?` where the list doesn't know it. The package itself says it in any case.
    pub licence: &'static str,
    /// The small picture, in the folder.
    pub picture: &'static str,
    /// Of the whole package, in MB. 0 when nobody has counted.
    pub megabytes: f32,
    /// Its words in small letters, for searching.
    words: String,
}

/// What may be done with a licence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fits {
    /// In games that are sold too, with the maker's name.
    Yes,
    /// The list doesn't say. Its package does, before anything else is fetched.
    Ask,
    No(&'static str),
}

/// Written the same way everywhere.
fn plain(licence: &str) -> String {
    licence.trim().to_lowercase().replace([' ', '_'], "-")
}

pub fn fits(licence: &str) -> Fits {
    let l = plain(licence);
    match l.as_str() {
        "cc-by-4.0" | "cc-by-3.0" | "cc0-1.0" | "apache-2.0" | "mit" | "bsd-2-clause" | "bsd-3-clause" => Fits::Yes,
        "" | "?" => Fits::Ask,
        _ if l.contains("-nc") => Fits::No("Its maker doesn't allow commercial use"),
        _ if l.contains("-nd") => Fits::No("Its maker doesn't allow changed versions"),
        _ if l.contains("-sa") || l.contains("gpl") => Fits::No("Whatever is made from it would need the same licence"),
        _ => Fits::No("It has a licence of its own, which Railshot can't judge"),
    }
}

/// How people write it, and where its text is.
pub fn licence(l: &str) -> (String, String) {
    let l = plain(l);
    match l.as_str() {
        "cc-by-4.0" => ("CC BY 4.0".into(), "https://creativecommons.org/licenses/by/4.0/".into()),
        "cc-by-3.0" => ("CC BY 3.0".into(), "https://creativecommons.org/licenses/by/3.0/".into()),
        "cc0-1.0" => ("CC0 1.0".into(), "https://creativecommons.org/publicdomain/zero/1.0/".into()),
        "apache-2.0" => ("Apache 2.0".into(), "https://www.apache.org/licenses/LICENSE-2.0".into()),
        "mit" => ("MIT".into(), "https://opensource.org/license/mit".into()),
        "" | "?" => ("Not known yet".into(), String::new()),
        _ => (l.to_uppercase(), format!("https://spdx.org/licenses/{l}.html")),
    }
}

impl Item {
    /// Its name for AI tools and for the folder it waits in.
    pub fn id(&self) -> String {
        if self.path.is_empty() { self.set.into() } else { format!("{}/{}", self.set, self.path) }
    }
    fn base(&self) -> String {
        let gap = if self.path.is_empty() { "" } else { "/" };
        format!("https://huggingface.co/datasets/{}/resolve/{}/{}{gap}", self.set, self.commit, self.path)
    }
    /// For people to read more.
    pub fn page(&self) -> String {
        format!("https://huggingface.co/datasets/{}/tree/{}/{}", self.set, self.commit, self.path)
    }
    /// The first part of where it belongs.
    pub fn group(&self) -> &'static str {
        self.kind.split('/').next().filter(|k| !k.is_empty()).unwrap_or("More")
    }
    /// A plain name for files, different for every version.
    fn key(&self) -> String {
        use sha2::{Digest, Sha256};
        let h = Sha256::digest(format!("{}@{}", self.id(), self.commit));
        let hex: String = h.iter().take(8).map(|b| format!("{b:02x}")).collect();
        let short: String = self.path.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(36).collect();
        format!("{short}-{hex}")
    }
    /// What its model is called while it is only looked at.
    pub fn model(&self, full: bool) -> String {
        format!("{PREFIX}{}{}", self.key(), if full { "-full" } else { "" })
    }
}

/// All of them: whole sets one after the other, NVIDIA's own first.
pub fn all() -> &'static [Item] {
    static ALL: OnceLock<Vec<Item>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut text = String::new();
        if flate2::read::GzDecoder::new(&include_bytes!("simready/list.txt.gz")[..]).read_to_string(&mut text).is_err() {
            return vec![];
        }
        let text: &'static str = text.leak();
        let (mut set, mut maker, mut commit) = ("", "", "");
        let mut all = Vec::with_capacity(7000);
        for line in text.lines() {
            let f: Vec<&'static str> = line.split('\t').collect();
            match f[..] {
                ["@", s, m] => (set, maker) = (s, m),
                [path, c, kind, title, licence, picture, tenths] => {
                    if !c.is_empty() {
                        commit = c;
                    }
                    let words = format!("{title} {maker} {path} {kind}").to_lowercase().replace(['_', '/'], " ");
                    all.push(Item { title, maker, set, path, commit, kind, licence, picture, megabytes: tenths.parse().unwrap_or(0.0) / 10.0, words });
                }
                _ => {}
            }
        }
        all
    })
}

/// The groups of the whole list and how many are in each, the largest first. What belongs to none comes last.
pub fn groups() -> &'static [(&'static str, usize)] {
    static ALL: OnceLock<Vec<(&'static str, usize)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut n: HashMap<&'static str, usize> = HashMap::new();
        all().iter().for_each(|i| *n.entry(i.group()).or_default() += 1);
        let mut n: Vec<_> = n.into_iter().collect();
        n.sort_by_key(|(name, count)| (*name == "More", std::cmp::Reverse(*count)));
        n
    })
}

/// The makers, each once, in the order of the list.
pub fn makers() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = vec![];
        for i in all() {
            if !out.contains(&i.maker) {
                out.push(i.maker);
            }
        }
        out
    })
}

/// Numbers of the assets with all these words, the best first. Words may be the beginning of longer ones. What isn't for commercial use stays out.
pub fn search(words: &str, group: Option<&str>, maker: Option<&str>) -> Vec<usize> {
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(|w| if w.len() > 3 { w.trim_end_matches('s').to_string() } else { w.into() }).collect();
    let mut found: Vec<(u32, usize)> = all()
        .iter()
        .enumerate()
        .filter(|(_, i)| !matches!(fits(i.licence), Fits::No(_)) && group.is_none_or(|g| g == i.group()) && maker.is_none_or(|m| m.eq_ignore_ascii_case(i.maker)))
        .filter_map(|(n, i)| {
            let title = i.title.to_lowercase();
            let mut far = 0;
            for w in &words {
                // In the title is better than in the category, and a whole word better than a part.
                let begins = |t: &str| t.split(' ').any(|p| p.starts_with(w.as_str()));
                far += if begins(&title) { 0 } else if begins(&i.words) { 2 } else if i.words.contains(w.as_str()) { 5 } else { return None };
            }
            Some((far * 10 + if words.is_empty() { 0 } else { title.split(' ').count().min(9) as u32 }, n))
        })
        .collect();
    found.sort();
    found.into_iter().map(|f| f.1).collect()
}

pub fn find(id: &str) -> Option<usize> {
    let id = id.trim().trim_start_matches("https://huggingface.co/datasets/");
    all().iter().position(|i| i.id().eq_ignore_ascii_case(id))
}

/// What stands beside a model that somebody else has made.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub title: String,
    pub maker: String,
    pub licence: String,
    pub licence_address: String,
    pub address: String,
    /// What was changed, which CC BY asks to say.
    pub changed: String,
    pub id: String,
    pub commit: String,
    /// What could not be read from its files.
    pub notes: Vec<String>,
}

impl Source {
    pub fn read(folder: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(folder.join(SOURCE)).ok()?).ok()
    }
}

/// The text that goes with an exported game, if anything in it asks for one. `models` are their folders.
pub fn credits(models: impl Iterator<Item = PathBuf>) -> Option<String> {
    let mut all: Vec<Source> = models.filter_map(|m| Source::read(&m)).collect();
    all.sort_by(|a, b| (&a.maker, &a.title).cmp(&(&b.maker, &b.title)));
    all.dedup();
    if all.is_empty() {
        return None;
    }
    let mut text = String::from("This game uses 3D models by other people. Thank you!\r\n");
    for s in all {
        text += &format!("\r\n\"{}\" by {}\r\n{}\r\nLicence: {} ({})\r\n{}\r\n", s.title, s.maker, s.address, s.licence, s.licence_address, s.changed);
    }
    Some(text)
}

pub fn folder() -> PathBuf {
    // Tests have a place of their own.
    if cfg!(test) { std::env::temp_dir().join(format!("railshot-simready-{}", std::process::id())) } else { railshot_front::pc::home().join("simready") }
}
fn models() -> PathBuf {
    folder().join("models")
}

/// Load what was fetched earlier. For `Library::need`.
pub fn open(name: &str) -> Result<Model, String> {
    let key = crate::assets::plain_name(name.strip_prefix(PREFIX).unwrap_or(name))?;
    Model::open(&models().join(key), |_| None).map_err(|_| "this asset isn't on the computer any more. Open it on the page Assets again".into())
}

/// What is known about a small picture.
#[derive(Clone)]
pub enum Small {
    Coming,
    Here(PathBuf),
    /// There is none, or it could not be fetched.
    None,
}

/// What the page and the AI tools share: pictures and assets on their way.
pub struct Shop {
    pictures: HashMap<usize, Small>,
    /// Wanted in this frame, and not there yet.
    wanted: Vec<usize>,
    job: Option<Job>,
    /// Why the last one didn't arrive.
    pub problem: Option<(usize, String)>,
    tell: mpsc::Sender<(usize, Option<PathBuf>)>,
    hear: mpsc::Receiver<(usize, Option<PathBuf>)>,
    /// How many bundles of pictures are on their way.
    bundles: Arc<std::sync::atomic::AtomicUsize>,
}

impl Default for Shop {
    fn default() -> Self {
        let (tell, hear) = mpsc::channel();
        Self { pictures: HashMap::new(), wanted: vec![], job: None, problem: None, tell, hear, bundles: Default::default() }
    }
}

impl Shop {
    /// The small picture of an asset. Asking for it is what fetches it.
    pub fn picture(&mut self, i: usize) -> Small {
        if let Some(s) = self.pictures.get(&i) {
            return s.clone();
        }
        let item = &all()[i];
        if item.picture.is_empty() {
            self.pictures.insert(i, Small::None);
            return Small::None;
        }
        let file = folder().join("pictures").join(format!("{}.png", item.key()));
        let s = if file.is_file() { Small::Here(file) } else { Small::Coming };
        if matches!(s, Small::Coming) {
            self.wanted.push(i);
        }
        self.pictures.insert(i, s.clone());
        s
    }
    /// Send for what was asked for, and take in what has arrived. Returns the finished asset.
    pub fn step(&mut self, library: &mut Library) -> Option<(usize, Result<Got, String>)> {
        use std::sync::atomic::Ordering::Relaxed;
        for (i, file) in self.hear.try_iter() {
            self.pictures.insert(i, file.map_or(Small::None, Small::Here));
        }
        // Somebody who scrolls quickly wants what is in front of them now, so the newest go first.
        while !self.wanted.is_empty() && self.bundles.load(Relaxed) < 3 {
            let some: Vec<usize> = self.wanted.split_off(self.wanted.len().saturating_sub(16));
            self.bundles.fetch_add(1, Relaxed);
            let (tell, bundles) = (self.tell.clone(), self.bundles.clone());
            std::thread::spawn(move || {
                fetch::pictures(&some, &tell);
                bundles.fetch_sub(1, Relaxed);
            });
        }
        let job = self.job.as_mut()?;
        let done = job.done()?;
        let i = job.item;
        self.job = None;
        match done {
            Ok((got, model)) => {
                library.models.retain(|m| m.0 != got.model);
                library.models.push((got.model.clone(), model));
                Some((i, Ok(got)))
            }
            Err(e) => {
                self.problem = Some((i, e.clone()));
                Some((i, Err(e)))
            }
        }
    }
    /// Something will change without anybody doing anything.
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.bundles.load(std::sync::atomic::Ordering::Relaxed) > 0 || !self.wanted.is_empty()
    }
    /// Begin to fetch an asset. The one before is given up.
    pub fn begin(&mut self, i: usize, full: bool) {
        if self.job.as_ref().is_some_and(|j| j.item == i && j.full == full) {
            return;
        }
        self.problem = None;
        self.job = Some(Job::start(i, full));
    }
    pub fn stop(&mut self) {
        self.job = None;
    }
    /// The one on its way, and what happens with it.
    pub fn now(&self) -> Option<(usize, fetch::Step)> {
        self.job.as_ref().map(|j| (j.item, j.step()))
    }
}

/// It was fetched before, so nothing has to be downloaded.
pub fn here(i: usize, full: bool) -> bool {
    models().join(format!("{}{}", all()[i].key(), if full { "-full" } else { "" })).join(SOURCE).is_file()
}

/// A name for its folder in the project: that of an earlier copy, or a new one.
pub fn name_in(models: &Path, item: &Item, full: bool) -> (String, bool) {
    let mut plain: String = item.title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while plain.contains("--") {
        plain = plain.replace("--", "-");
    }
    let plain: String = plain.trim_matches('-').chars().take(40).collect();
    let plain = format!("{}{}", if plain.is_empty() { "asset" } else { plain.trim_end_matches('-') }, if full { "-full" } else { "" });
    for n in 1.. {
        let name = if n == 1 { plain.clone() } else { format!("{plain}-{n}") };
        let taken = [models.join(&name), models.join(format!("{name}.json")), models.join(format!("{name}.stl"))].iter().any(|p| p.exists());
        if !taken {
            return (name, false);
        }
        if Source::read(&models.join(&name)).is_some_and(|s| s.id == item.id() && s.commit == item.commit) {
            return (name, true);
        }
    }
    (plain, false)
}

/// Copy an asset that was fetched into the project, with what its licence asks for. Returns its name there.
pub fn keep(to: &Path, i: usize, full: bool) -> Result<String, String> {
    let item = &all()[i];
    let from = models().join(format!("{}{}", item.key(), if full { "-full" } else { "" }));
    let (name, here) = name_in(to, item, full);
    if here {
        return Ok(name);
    }
    let show = |e: std::io::Error| format!("{name} could not be put into the project: {e}");
    // Beside it first, so that a full disk never leaves half of one.
    let new = to.join(format!("{name}.new"));
    let _ = std::fs::remove_dir_all(&new);
    copy(&from, &new).map_err(show)?;
    std::fs::rename(&new, to.join(&name)).map_err(show)?;
    Ok(name)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let to = to.join(f.file_name());
        if f.file_type()?.is_dir() { copy(&f.path(), &to)? } else { std::fs::copy(f.path(), to).map(drop)? }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_whole() {
        let all = all();
        assert!(all.len() > 6000, "{}", all.len());
        let mut ids = std::collections::HashSet::new();
        for i in all {
            assert!(ids.insert(i.id()), "{} stands twice", i.id());
            assert!(!i.title.is_empty() && !i.maker.is_empty() && i.commit.len() == 40 && i.set.split('/').count() == 2, "{i:?}");
            let fine = |p: &str| !p.contains(['\\', ':', '?', '#']) && p.split('/').all(|s| s != "..");
            assert!(fine(i.path) && fine(i.picture), "{i:?}");
            crate::assets::plain_name(i.model(true).strip_prefix(PREFIX).unwrap()).unwrap();
        }
        assert!(groups().iter().any(|g| g.0 == "Hospital") && makers()[0] == "NVIDIA");
    }

    #[test]
    fn words_find_the_right_things() {
        let titles = |w: &str| search(w, None, None).into_iter().map(|i| all()[i].title.to_lowercase()).collect::<Vec<_>>();
        assert!(titles("kettle").len() > 3 && titles("kettles")[0].contains("kettle"));
        assert!(titles("xray arm")[0].contains("arm"), "{:?}", &titles("xray arm")[..1]);
        assert!(titles("no such thing at all").is_empty());
        assert!(search("", Some("Robots"), None).len() > 100);
        assert!(search("", None, Some("comau")).iter().all(|i| all()[*i].maker == "Comau"));
    }

    #[test]
    fn only_licences_for_everybody_fit() {
        assert!(fits("CC-BY-4.0") == Fits::Yes && fits("?") == Fits::Ask);
        for l in ["cc-by-nc-4.0", "CC BY-NC-SA 4.0", "cc-by-nd-4.0", "cc-by-sa-4.0", "gpl-3.0", "other", "nvidia-isaac-sim"] {
            assert!(matches!(fits(l), Fits::No(_)), "{l}");
        }
    }

    #[test]
    fn credits_name_everybody_once() {
        let root = std::env::temp_dir().join(format!("railshot-credits-{}", std::process::id()));
        for n in ["a", "b", "own"] {
            std::fs::create_dir_all(root.join(n)).unwrap();
        }
        let s = Source { title: "Kettle".into(), maker: "NVIDIA".into(), licence: "CC BY 4.0".into(), ..Default::default() };
        for n in ["a", "b"] {
            std::fs::write(root.join(n).join(SOURCE), serde_json::to_string(&s).unwrap()).unwrap();
        }
        let text = credits(["a", "b", "own"].iter().map(|n| root.join(n))).unwrap();
        assert_eq!(text.matches("\"Kettle\" by NVIDIA").count(), 1);
        assert!(text.contains("CC BY 4.0") && credits([root.join("own")].into_iter()).is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}

//! Looks at the engines that AI tools use, for the page where a person can watch them.

use crate::pc;
use base64::Engine as _;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What an engine writes about itself.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub pid: u32,
    pub name: String,
    pub about: String,
    pub by: String,
    pub port: Option<u16>,
    pub token: String,
    pub started: u64,
    pub root: std::path::PathBuf,
    pub background: bool,
    pub open: bool,
    /// The person plays in it.
    pub playing: bool,
    /// Only here to measure speed, so it has no pictures.
    pub measures: bool,
    /// Only here to film clips of what has changed. It gives no pictures while it does.
    pub films: bool,
    pub waiting: Option<String>,
    /// When an AI tool asked it for something the last time, in milliseconds since 1970.
    pub worked: u64,
}

impl Entry {
    /// Somebody works with it. One that was only left open doesn't count.
    pub fn busy(&self) -> bool {
        self.background && !self.measures && (crate::project::now() * 1000).saturating_sub(self.worked.max(self.started)) < 180_000
    }
}

#[derive(Clone, Default)]
pub struct Test {
    pub entry: Entry,
    pub doing: String,
    pub scene: String,
    /// Seconds ago, and what was done. The newest first.
    pub recent: Vec<(u64, String)>,
    pub errors: u64,
    pub picture: Option<egui::TextureHandle>,
    /// Why there is no answer.
    pub trouble: Option<String>,
    pub(crate) asked: bool,
}

pub struct Watcher {
    pub tests: Arc<Mutex<Vec<Test>>>,
    /// The person is looking, so pictures are worth making.
    looking: Arc<AtomicBool>,
}

impl Watcher {
    pub fn new(ctx: &egui::Context) -> Self {
        let own = Self { tests: Arc::default(), looking: Arc::default() };
        let (tests, looking, ctx) = (Arc::downgrade(&own.tests), own.looking.clone(), ctx.clone());
        std::thread::spawn(move || {
            while let Some(tests) = tests.upgrade() {
                look(&tests, looking.load(Relaxed), &ctx);
                drop(tests);
                // Someone who opens the page gets a picture at once.
                let was = looking.load(Relaxed);
                for _ in 0..if was { 7 } else { 20 } {
                    std::thread::sleep(Duration::from_millis(100));
                    if looking.load(Relaxed) != was {
                        break;
                    }
                }
            }
        });
        own
    }

    /// For pictures: these, and nothing else is looked for.
    pub fn still(tests: Vec<Test>) -> Self {
        Self { tests: Arc::new(Mutex::new(tests)), looking: Arc::default() }
    }

    pub fn look(&self, yes: bool) {
        self.looking.store(yes, Relaxed);
    }

    pub fn now(&self) -> Vec<Test> {
        self.tests.lock().map(|t| t.clone()).unwrap_or_default()
    }
}

fn look(tests: &Arc<Mutex<Vec<Test>>>, closely: bool, ctx: &egui::Context) {
    let engines: Vec<Entry> = pc::engines().into_iter().filter(|e| e.background).collect();
    let Ok(mut now) = tests.lock() else { return };
    let before = now.len();
    now.retain(|t| engines.iter().any(|e| e.pid == t.entry.pid));
    for e in engines {
        match now.iter_mut().find(|t| t.entry.pid == e.pid) {
            Some(t) => t.entry = e,
            None => now.push(Test { entry: e, ..Default::default() }),
        }
    }
    if closely || before != now.len() {
        ctx.request_repaint();
    }
    // Each one by itself: the first picture of an engine takes a while, and that must not hold up the others.
    for t in now.iter_mut().filter(|t| closely && !t.asked && t.entry.waiting.is_none() && !t.entry.films) {
        let Some(port) = t.entry.port else { continue };
        t.asked = true;
        let (pid, token, tests, ctx) = (t.entry.pid, t.entry.token.clone(), Arc::downgrade(tests), ctx.clone());
        std::thread::spawn(move || {
            let answer = pc::ask(port, &token, "glance", Duration::from_secs(200));
            let Some(tests) = tests.upgrade() else { return };
            let Ok(mut tests) = tests.lock() else { return };
            if let Some(t) = tests.iter_mut().find(|t| t.entry.pid == pid) {
                t.asked = false;
                t.trouble = answer.as_ref().err().cloned();
                if let Ok(v) = answer {
                    t.fill(&v, &ctx);
                }
            }
            ctx.request_repaint();
        });
    }
}

impl Test {
    fn fill(&mut self, v: &serde_json::Value, ctx: &egui::Context) {
        let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
        (self.doing, self.scene, self.errors) = (text("doing"), text("scene"), v["errors"].as_u64().unwrap_or(0));
        self.recent = v["recent"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_u64()?, r[1].as_str()?.to_string()))).collect();
        self.recent.sort_by_key(|r| r.0);
        let png = v["png"].as_str().and_then(|p| base64::prelude::BASE64_STANDARD.decode(p).ok());
        let Some(i) = png.and_then(|p| image::load_from_memory(&p).ok()) else { return };
        let i = i.to_rgba8();
        let i = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
        match &mut self.picture {
            Some(p) => p.set(i, egui::TextureOptions::LINEAR),
            None => self.picture = Some(ctx.load_texture(format!("test {}", self.entry.pid), i, egui::TextureOptions::LINEAR)),
        }
    }
}

/// Without waiting for the answer: the engine may be busy.
pub fn tell(e: &Entry, command: &'static str) {
    let (Some(port), token) = (e.port, e.token.clone()) else { return };
    std::thread::spawn(move || pc::ask(port, &token, command, Duration::from_secs(200)));
}

/// An engine that is busy sees the note, and one that is free hears the command sooner.
pub fn stop(e: &Entry) {
    let _ = std::fs::write(pc::home().join("running").join(format!("{}.stop", e.pid)), "");
    tell(e, "quit");
}

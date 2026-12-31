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
    pub background: bool,
    pub open: bool,
    pub waiting: Option<String>,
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

    pub fn look(&self, yes: bool) {
        self.looking.store(yes, Relaxed);
    }

    pub fn now(&self) -> Vec<Test> {
        self.tests.lock().map(|t| t.clone()).unwrap_or_default()
    }
}

fn look(tests: &Mutex<Vec<Test>>, closely: bool, ctx: &egui::Context) {
    let old = tests.lock().map(|t| t.clone()).unwrap_or_default();
    let new: Vec<Test> = pc::engines()
        .into_iter()
        .filter(|e| e.background)
        .map(|entry| {
            let mut t = old.iter().find(|t| t.entry.pid == entry.pid).cloned().unwrap_or_default();
            if let (true, Some(port), None) = (closely, entry.port, &entry.waiting)
                && let Ok(v) = pc::ask(port, &entry.token, "glance", Duration::from_secs(8))
            {
                let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
                (t.doing, t.scene, t.errors) = (text("doing"), text("scene"), v["errors"].as_u64().unwrap_or(0));
                t.recent = v["recent"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_u64()?, r[1].as_str()?.to_string()))).collect();
                t.recent.sort_by_key(|r| r.0);
                let png = v["png"].as_str().and_then(|p| base64::prelude::BASE64_STANDARD.decode(p).ok());
                if let Some(i) = png.and_then(|p| image::load_from_memory(&p).ok()) {
                    let i = i.to_rgba8();
                    let i = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
                    match &mut t.picture {
                        Some(p) => p.set(i, egui::TextureOptions::LINEAR),
                        None => t.picture = Some(ctx.load_texture(format!("test {}", entry.pid), i, egui::TextureOptions::LINEAR)),
                    }
                }
            }
            t.entry = entry;
            t
        })
        .collect();
    let changed = closely || old.len() != new.len();
    if let Ok(mut t) = tests.lock() {
        *t = new;
    }
    if changed {
        ctx.request_repaint();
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

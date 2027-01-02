//! Clips of what AI has changed: the newest on the homepage, and all of them in a small window.

use super::*;
use crate::clips::{self, Clip};
use std::collections::hash_map::Entry;

/// How many stand in the small window.
const MANY: usize = 9;

/// The pictures of the clips that are on the screen.
#[derive(Default)]
pub(super) struct Reel {
    shown: HashMap<PathBuf, (u32, Option<egui::TextureHandle>)>,
    /// Since when the one on the homepage plays by itself.
    since: Option<(PathBuf, f64)>,
}

impl Home {
    pub(super) fn look_for_clips(&self, ctx: &egui::Context) {
        if !self.demo {
            let project = self.project.clone();
            self.in_background(ctx, move || News::Clips(clips::list(&project)));
        }
    }

    /// Those that were deleted give their picture back.
    pub(super) fn take_clips(&mut self, all: Vec<Clip>) {
        self.reel.shown.retain(|f, _| all.iter().any(|c| c.folder == *f));
        self.clips = all;
    }

    /// One moment of a clip. Only the next picture is read, and only when it is time for it.
    fn moment(&mut self, ui: &Ui, clip: &Clip, i: u32) -> Option<(egui::TextureId, Vec2)> {
        let read = |i| clip.frame(i).and_then(|j| image::load_from_memory(&j).ok()).map(|p| p.to_rgb8());
        let texture = match self.reel.shown.entry(clip.folder.clone()) {
            Entry::Vacant(e) => &e.insert((i, read(i).map(|p| look::rgb_texture(ui.ctx(), "clip", &p)))).1,
            Entry::Occupied(e) => {
                let (at, t) = e.into_mut();
                if *at != i
                    && let (Some(t), Some(p)) = (t.as_mut(), read(i))
                {
                    t.set(egui::ColorImage::from_rgb([p.width() as usize, p.height() as usize], &p), egui::TextureOptions::LINEAR);
                }
                *at = i;
                t
            }
        };
        texture.as_ref().map(|t| (t.id(), t.resolution_vec2()))
    }

    fn clip_picture(&mut self, ui: &Ui, clip: &Clip, r: Rect, corner: egui::CornerRadius, plays: Option<f64>) {
        let i = plays.map_or_else(|| clip.best(), |t| clip.at(t));
        if plays.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(1000 / clips::RATE as u64));
        }
        let t = match self.moment(ui, clip, i) {
            Some(t) => Some(t),
            // Its pictures are gone, but the scene may still have one.
            None => self.scene_picture(ui.ctx(), &self.project.clone(), &clip.about.scene, false),
        };
        ui.painter().rect_filled(r, corner, self.colours.tile);
        if let Some(t) = t {
            look::picture_round(ui.painter(), t, r, corner, Color32::WHITE);
        }
    }

    /// The newest clip, in place of an idea.
    pub(super) fn clip_card(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let Some(clip) = self.clips.first().cloned() else { return };
        let (p, c, time) = (ui.painter().clone(), self.colours, ui.input(|i| i.time));
        look::panel(&p, &c, r, 38.0);
        let q = Rect::from_min_size(r.min, vec2(r.width(), 208.0));
        let a = look::tap(ui, "Watch what AI changed", q);
        // A new one plays twice by itself. After that it waits for the mouse.
        let new = self.reel.since.as_ref().is_none_or(|s| s.0 != clip.folder);
        if new {
            self.reel.since = Some((clip.folder.clone(), if clip.about.seen { f64::NEG_INFINITY } else { time }));
        }
        let gone = time - self.reel.since.as_ref().map_or(time, |s| s.1);
        let by_itself = gone < clip.about.seconds as f64 * 2.0 && ui.input(|i| i.focused);
        let plays = if by_itself { Some(gone) } else { a.hovered().then_some(time) };
        self.clip_picture(ui, &clip, q, start::top_round(38), plays);
        if gone > clip.about.seconds as f64 && !clip.about.seen {
            self.clips[0].about.seen = true;
            if !self.demo {
                let mut clip = clip.clone();
                std::thread::spawn(move || clip.mark_seen().map_err(|e| pc::log(&e)));
            }
        }
        start::badge(&p, r.min + vec2(16.0, 16.0), if clip.about.seen { "What AI changed" } else { "While you were away" });
        if plays.is_none() {
            p.circle_filled(q.center(), 27.0, Color32::from_black_alpha(190));
            look::icon(&p, icon::PLAY, q.center() + vec2(1.0, 0.0), 22.0, 2.0, HOT);
        }
        look::focus(&p, &a, q, 38.0);
        if a.clicked() {
            *wish = Some(Do::Clip(clip.folder.clone()));
        }
        let y = (q.bottom() + r.bottom()) * 0.5;
        let words = if self.clips.len() > 1 { format!("All {} clips", self.clips.len()) } else { "Watch it".into() };
        let what = if self.clips.len() > 1 { Do::Pop(Pop::Clips) } else { Do::Clip(clip.folder.clone()) };
        let (a, b) = look::pill(ui, &c, pos2(r.right() - 20.0, y - 21.0), true, 42.0, Kind::Plain, None, &words);
        self.under.insert("clips", b);
        if a.clicked() {
            *wish = Some(what);
        }
        let room = b.left() - r.left() - 36.0;
        look::short(&p, pos2(r.left() + 24.0, y - 11.0), &clip.about.title, 17.0, 600.0, c.ink, room);
        look::short(&p, pos2(r.left() + 24.0, y + 12.0), &made_by(&clip), 14.0, 400.0, c.muted, room);
    }

    /// The newest ones side by side. One plays while the mouse is on it, and a press opens the video.
    pub(super) fn clip_grid(&mut self, ui: &mut Ui, r: Rect, wish: &mut Option<Do>) {
        let (c, time) = (self.colours, ui.input(|i| i.time));
        let width = (r.width() - 28.0) / 3.0;
        let all: Vec<Clip> = self.clips.iter().take(MANY).cloned().collect();
        for (n, clip) in all.into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2((n % 3) as f32 * (width + 14.0), (n / 3) as f32 * ROW), vec2(width, ROW - 64.0));
            ui.push_id(&clip.folder, |ui| {
                let a = look::tap(ui, &clip.about.title, q);
                self.clip_picture(ui, &clip, q, look::round(20.0), a.hovered().then_some(time));
                let p = ui.painter().clone();
                if !clip.about.seen {
                    p.circle_filled(q.left_top() + vec2(18.0, 18.0), 5.0, HOT);
                }
                look::focus(&p, &a, q, 20.0);
                if a.clicked() {
                    *wish = Some(Do::Clip(clip.folder.clone()));
                }
                look::short(&p, pos2(q.left() + 4.0, q.bottom() + 16.0), &clip.about.title, 15.0, 500.0, c.ink, width - 44.0);
                look::short(&p, pos2(q.left() + 4.0, q.bottom() + 36.0), &made_by(&clip), 13.0, 400.0, c.muted, width - 44.0);
                if look::round_button(ui, &c, "Delete this clip", pos2(q.right() - 17.0, q.bottom() + 26.0), 34.0, icon::TRASH, None).on_hover_text("Delete this clip").clicked() {
                    *wish = Some(Do::DeleteClip(clip.folder.clone()));
                }
            });
        }
    }

    pub(super) fn clips_height(&self) -> f32 {
        self.clips.len().min(MANY).div_ceil(3) as f32 * ROW - 6.0
    }

    pub(super) fn open_clip(&mut self, folder: &Path, time: f64) {
        let Some(clip) = self.clips.iter_mut().find(|c| c.folder == folder) else { return };
        if self.demo {
            return;
        }
        if let Err(e) = clip.mark_seen() {
            pc::log(&e);
        }
        match &clip.video {
            Some(v) => pc::show(&v.display().to_string()),
            // Without a video its pictures play on the card.
            None => {
                self.reel.since = Some((folder.into(), time));
                self.say("This PC could not make a video of it, so it only plays here.", false, time);
            }
        }
    }

    pub(super) fn delete_clip(&mut self, folder: &Path, time: f64) {
        let Some(i) = self.clips.iter().position(|c| c.folder == folder) else { return };
        if !self.demo
            && let Err(e) = self.clips[i].delete()
        {
            return self.say(&e, true, time);
        }
        self.clips.remove(i);
        self.reel.shown.remove(folder);
        if self.clips.is_empty() {
            self.pop = None;
        }
    }

    /// Made up, for pictures and tests.
    pub(super) fn some_clips(now: u64) -> Vec<Clip> {
        let all = [("Six painted heroes joined the fight", "gaslight-lanes", 40, false), ("The long jump is a little easier", "rooftop-run", 190, true), ("Two more bridges over the river", "wild-valley", 1500, true), ("Lanterns along the shore", "summer-road-dusk", 2000, true)];
        let about = |(title, scene, minutes, seen): (&str, &str, u64, bool)| clips::About { title: title.into(), scene: scene.into(), scene_name: pc::title(scene), by: "Claude".into(), made: (now - minutes * 60) * 1000, seen, seconds: 4.0, frames: 48, before: true };
        all.into_iter().map(|a| Clip { folder: a.1.into(), about: about(a), video: None }).collect()
    }
}

/// How high a row in the small window is.
const ROW: f32 = 226.0;

fn made_by(clip: &Clip) -> String {
    let who = if clip.about.by.is_empty() { "AI" } else { &clip.about.by };
    format!("{who}, {}", project::ago(clip.about.made / 1000, project::now()))
}

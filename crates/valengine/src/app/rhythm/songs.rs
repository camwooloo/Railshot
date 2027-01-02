//! The songs in the folder of the beatmaps: their list, and making, copying and deleting them.
use super::{Phase, RhythmStage};
use crate::app::host::Host;
use crate::app::menu::collection::passes;
use crate::app::menu::kit::{MenuKit, UNDER_SUBTABS};
use crate::rhythm::beatmap::Beatmap;
use crate::settings::Settings;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

const EXTENSION: &str = "beatmap";
/// Seconds: files put in the folder by hand show up by themselves.
const LOOKS_AGAIN: f64 = 2.0;
/// Folders inside of folders.
const DEEPEST: usize = 16;

#[derive(Clone, Default)]
pub(super) struct Song {
    file: PathBuf,
    changed: Option<SystemTime>,
    title: String,
    /// Why it cannot be read.
    error: String,
    orbs: usize,
    video: PathBuf,
    has_video: bool,
}

impl Song {
    pub fn named(&self) -> (String, PathBuf) {
        (self.title.clone(), self.file.clone())
    }
}

pub(super) fn text_of(p: &Path) -> String {
    p.to_string_lossy().into()
}

fn name_of(p: Option<&std::ffi::OsStr>) -> String {
    p.unwrap_or_default().to_string_lossy().into()
}

/// The beatmaps in a folder and its subfolders.
fn beatmaps_in(folder: &Path, deep: usize, found: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        // what a link leads to is not looked through
        let Ok(kind) = f.file_type() else { continue };
        if kind.is_dir() {
            if deep > 0 {
                beatmaps_in(&f.path(), deep - 1, found);
            }
        } else if f.path().extension().is_some_and(|e| e == EXTENSION) {
            found.push(f.path());
        }
    }
}

/// Without the steps that lead nowhere.
fn tidy(p: &Path) -> PathBuf {
    let mut r = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if r.file_name().is_some() => {
                r.pop();
            }
            c => r.push(c),
        }
    }
    r
}

impl RhythmStage {
    /// Only files that changed are read again.
    pub(super) fn list_songs(&mut self, now: f64) {
        self.listed_at = now;
        let mut files = Vec::new();
        beatmaps_in(&self.folder, DEEPEST, &mut files);
        let mut fresh = Vec::new();
        for file in files {
            let Ok(changed) = file.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let old = (self.songs.iter()).find(|s| s.file == file && s.changed == Some(changed));
            if let Some(old) = old.filter(|s| s.has_video) {
                fresh.push(old.clone());
                continue;
            }
            let mut s = Song {
                title: name_of(file.file_stem()),
                changed: Some(changed),
                ..Default::default()
            };
            match Beatmap::load(&file) {
                Ok(m) => {
                    s.orbs = m.played().orbs.len();
                    s.has_video = m.video.exists();
                    (s.title, s.video) = (m.title, m.video);
                }
                Err(e) => s.error = e,
            }
            s.file = file;
            fresh.push(s);
        }
        fresh.sort_by(|a, b| (&a.title, &a.file).cmp(&(&b.title, &b.file)));
        self.songs = fresh;
    }

    /// Each song gets a folder of its own, where other beatmaps of the same video can live too.
    pub(super) fn create_song(&mut self, video: PathBuf, now: f64) {
        let title = name_of(video.file_stem());
        let mut name = title.clone();
        let mut n = 2;
        while self.folder.join(&name).exists() {
            name = format!("{title} {n}");
            n += 1;
        }
        let file = self.folder.join(&name).join(format!("{name}.{EXTENSION}"));
        let mut m = Beatmap::default();
        (m.title, m.video) = (name, video);
        if m.save(&file).is_err() {
            let folder = text_of(&self.folder);
            self.notice = format!("The beatmap could not be saved in {folder}");
            return;
        }
        self.list_songs(now);
        self.edit(&file, true);
    }

    fn copy_song(&mut self, file: &Path, now: f64) {
        let mut m = match Beatmap::load(file) {
            Ok(m) => m,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let name = name_of(file.file_stem());
        let place = |n| file.with_file_name(format!("{name} {n}.{EXTENSION}"));
        let n = (2..).find(|n| !place(*n).exists()).unwrap_or(2);
        m.title += &format!(" {n}");
        if m.save(&place(n)).is_err() {
            self.notice = "The copy could not be saved".into();
        }
        self.list_songs(now);
    }

    /// The video is in the folder of the beatmaps and no other beatmap uses it.
    fn owns_video(&self, song: &Song) -> bool {
        let same = |a: &Path, b: &Path| {
            a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
        };
        song.has_video
            && tidy(&song.video).starts_with(tidy(&self.folder))
            && !(self.songs.iter()).any(|s| s.file != song.file && same(&s.video, &song.video))
    }

    fn delete_song(&mut self, host: &dyn Host, now: f64) {
        let Some(song) = self.to_delete.take() else {
            return;
        };
        self.notice.clear();
        let with_video = self.deletes_video && self.owns_video(&song);
        if song.file == self.file || with_video && song.video == self.map.video {
            // it is the one on the screen
            self.video.close();
            self.phase = Phase::Empty;
            self.map = Beatmap::default();
            self.file = PathBuf::new();
        }
        if !host.recycle(&song.file) {
            self.notice = "The beatmap could not be deleted".into();
        } else {
            if with_video && !host.recycle(&song.video) {
                self.notice = "The video could not be deleted".into();
            }
            // the folder of the song only goes away when nothing is left in it
            if let Some(home) = song.file.parent().filter(|h| *h != self.folder) {
                _ = std::fs::remove_dir(home);
            }
        }
        self.list_songs(now);
    }

    /// Inside the menu. True: a song was chosen, go play.
    pub fn draw_songs(
        &mut self,
        kit: &mut MenuKit,
        settings: &mut Settings,
        host: &dyn Host,
        now: f64,
    ) -> bool {
        if now - self.listed_at > LOOKS_AGAIN && !kit.desk.holds_any() {
            self.list_songs(now);
        }
        if kit.side("NEW SONG FROM A VIDEO") {
            self.picker.open(host);
        }
        if kit.side("OPEN THE FOLDER") {
            _ = std::fs::create_dir_all(&self.folder);
            host.show_folder(&self.folder);
        }
        kit.side_search(&mut self.filter, 64);
        if !self.notice.is_empty() {
            kit.side_text(&self.notice);
        }
        let mut chosen = None;
        kit.begin_list("songs", UNDER_SUBTABS);
        kit.section("SONGS");
        if self.songs.is_empty() {
            kit.note("No songs yet. Choose an MP4 video and place the orbs over it, or put .beatmap files in the folder.");
        }
        for s in &self.songs {
            let place = text_of(s.file.strip_prefix(&self.folder).unwrap_or(&s.file));
            if !self.filter.is_empty() && !passes(&self.filter, &format!("{} {place}", s.title)) {
                continue;
            }
            kit.desk.push(&place);
            let (detail, off) = if !s.error.is_empty() {
                ("cannot be read".into(), 7)
            } else if !s.has_video {
                ("video not found".into(), 1)
            } else {
                (format!("{} orbs", s.orbs), 0)
            };
            let buttons = ["PLAY", "EDIT", "COPY", "DELETE"];
            if let Some(k) = kit.actions(&s.title, &detail, &buttons, off) {
                chosen = Some((k, s.clone()));
            }
            kit.desk.pop();
        }
        kit.section("WHILE PLAYING");
        kit.on_off_number("Show the Video", &mut settings.music_video, None);
        let banner = &mut settings.music_banner;
        kit.on_off_number("Kill Banner on Each Perfect", banner, None);
        kit.end_list();

        let (which, song) = chosen.map_or((9, None), |(k, s)| (k, Some(s)));
        if which == 3 {
            self.to_delete = song.clone();
            self.deletes_video = false;
            kit.ask("delete song");
        }
        let owns = (self.to_delete.as_ref()).is_some_and(|s| self.owns_video(s));
        let title = self.to_delete.as_ref().map_or("", |s| &s.title);
        let kept = if owns { "" } else { " The video file is kept." };
        let text = format!("Delete \"{title}\"? It goes to the Recycle Bin.{kept}");
        let too = "Delete its video in the beatmaps folder too";
        let check = owns.then_some((too, &mut self.deletes_video));
        if kit.confirm("delete song", "DELETE SONG", &text, "DELETE", check) {
            self.delete_song(host, now);
        }
        let Some(song) = song else { return false };
        match which {
            2 => self.copy_song(&song.file, now),
            1 => self.edit(&song.file, false),
            0 if self.open(&song.file) => {
                self.phase = Phase::Loading;
                self.begin(0.0);
                return true;
            }
            _ => {}
        }
        false
    }
}

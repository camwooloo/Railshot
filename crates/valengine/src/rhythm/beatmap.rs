//! A song of the rhythm mode: the video that plays and when and where each orb appears. Saved as a text file, one orb per line.
use crate::math::clamp;
use crate::text::{Reader, short};
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrbType {
    #[default]
    Tap,
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orb {
    pub kind: OrbType,
    /// When the timing ring closes, in seconds of the video.
    pub time: f64,
    /// Center on the video, 0 to 1 from the top left corner.
    pub x: f32,
    pub y: f32,
    /// ms of shots a hold orb asks for after the first hit.
    pub hold: f32,
    /// Only in memory: tells the orbs apart while they are edited.
    pub id: u32,
}

impl Default for Orb {
    fn default() -> Self {
        Self {
            kind: OrbType::Tap,
            time: 0.0,
            x: 0.5,
            y: 0.5,
            hold: 1000.0,
            id: 0,
        }
    }
}

impl Orb {
    pub fn end(&self) -> f64 {
        if self.kind == OrbType::Hold {
            self.time + f64::from(self.hold / 1000.0)
        } else {
            self.time
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beatmap {
    pub title: String,
    pub video: PathBuf,
    /// ms from the orb appearing to its timing.
    pub approach: f32,
    /// Radius of the orbs, as a fraction of the video height.
    pub size: f32,
    /// ms before and after the timing.
    pub perfect: f32,
    /// ms the orb still waits after the timing.
    pub late: f32,
    /// Beat grid of the editor; `first_beat` in seconds.
    pub bpm: f32,
    pub first_beat: f32,
    /// Parts of a beat the editor snaps to.
    pub division: i32,
    /// The part of the video that is played, in seconds; end 0: until the video ends.
    pub start: f64,
    pub end: f64,
    /// In time order; the ones outside that part stay in the file, but are not played.
    pub orbs: Vec<Orb>,
    next_id: u32,
}

impl Default for Beatmap {
    fn default() -> Self {
        Self {
            title: String::new(),
            video: PathBuf::new(),
            approach: 900.0,
            size: 0.085,
            perfect: 80.0,
            late: 250.0,
            bpm: 120.0,
            first_beat: 0.0,
            division: 2,
            start: 0.0,
            end: 0.0,
            orbs: Vec::new(),
            next_id: 1,
        }
    }
}

const TAG: &str = "VALBEAT1";
/// Seconds of song left by a cut.
const SHORTEST_CUT: f64 = 1.0;

impl Beatmap {
    /// Gives it an id.
    pub fn add(&mut self, orb: Orb) {
        self.orbs.push(Orb {
            id: self.next_id,
            ..orb
        });
        self.next_id += 1;
        self.sort();
    }

    pub fn sort(&mut self) {
        self.orbs.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    pub fn find(&mut self, id: u32) -> Option<&mut Orb> {
        self.orbs.iter_mut().find(|o| o.id == id)
    }

    pub fn plays(&self, time: f64) -> bool {
        time >= self.start && (self.end <= 0.0 || time < self.end)
    }

    /// Cuts the song; the other side of the cut gives way when it is in the way.
    pub fn start_at(&mut self, time: f64) {
        self.start = time.max(0.0);
        if self.end > 0.0 && self.end < self.start + SHORTEST_CUT {
            self.end = 0.0;
        }
    }

    pub fn end_at(&mut self, time: f64) {
        self.end = time.max(SHORTEST_CUT);
        if self.end < self.start + SHORTEST_CUT {
            self.start = 0.0;
        }
    }

    /// Only the orbs inside the cut, with the holds ending there at most.
    pub fn played(&self) -> Beatmap {
        let mut m = self.clone();
        m.orbs.retain(|o| self.plays(o.time));
        if self.end > 0.0 {
            for o in m.orbs.iter_mut().filter(|o| o.end() > self.end) {
                o.hold = (((self.end - o.time) * 1000.0) as f32).max(100.0);
            }
        }
        m
    }

    /// Nearest line of the beat grid.
    pub fn snap(&self, time: f64) -> f64 {
        let step = 60.0 / f64::from(self.bpm) / f64::from(self.division);
        let first = f64::from(self.first_beat);
        (first + ((time - first) / step).round() * step).max(0.0)
    }

    /// Files written outside the application may have anything in them.
    pub fn load(file: &Path) -> Result<Beatmap, String> {
        let text = std::fs::read(file).map_err(|_| "The file could not be opened")?;
        let text = String::from_utf8(text).map_err(|_| "The text of the file is not UTF-8")?;
        // some text editors add this mark
        let mut lines = text.strip_prefix('\u{feff}').unwrap_or(&text).lines();
        if !lines.next().unwrap_or_default().starts_with(TAG) {
            return Err(format!("The first line is not {TAG}"));
        }
        let mut m = Beatmap::default();
        for line in lines {
            let mut s = Reader::new(line);
            let name = s.word().unwrap_or_default();
            let rest = line.get(name.len() + 1..).unwrap_or_default();
            let number = |s: &mut Reader, target: &mut f32, lo, hi| {
                if let Some(v) = s.f32() {
                    *target = clamp(v, lo, hi);
                }
            };
            match name {
                "title" => m.title = rest.into(),
                "video" => m.video = rest.into(),
                "approach" => number(&mut s, &mut m.approach, 200.0, 3000.0),
                "size" => number(&mut s, &mut m.size, 0.03, 0.25),
                "perfect" => number(&mut s, &mut m.perfect, 10.0, 300.0),
                "late" => number(&mut s, &mut m.late, 50.0, 1000.0),
                "bpm" => number(&mut s, &mut m.bpm, 20.0, 400.0),
                "first_beat" => number(&mut s, &mut m.first_beat, 0.0, 3600.0),
                "start" | "end" => {
                    if let Some(v) = s.f64() {
                        *(if name == "start" {
                            &mut m.start
                        } else {
                            &mut m.end
                        }) = v.max(0.0);
                    }
                }
                "division" => {
                    let mut v = 2.0;
                    number(&mut s, &mut v, 1.0, 8.0);
                    m.division = v as i32;
                }
                "tap" | "hold" => {
                    let (Some(time), Some(x), Some(y)) = (s.f64(), s.f32(), s.f32()) else {
                        continue;
                    };
                    if time < 0.0 {
                        continue;
                    }
                    let mut o = Orb {
                        time,
                        x: clamp(x, 0.0, 1.0),
                        y: clamp(y, 0.0, 1.0),
                        ..Default::default()
                    };
                    if name == "hold" {
                        o.kind = OrbType::Hold;
                        number(&mut s, &mut o.hold, 100.0, 60000.0);
                    }
                    m.orbs.push(Orb { id: m.next_id, ..o });
                    m.next_id += 1;
                }
                _ => {}
            }
        }
        m.sort();
        if m.end > 0.0 && m.end <= m.start {
            m.end = 0.0;
        }
        // a video that travels together with the beatmap
        let folder = file.parent().unwrap_or(Path::new(""));
        if m.video.is_relative() {
            m.video = folder.join(&m.video);
        } else if !m.video.exists() {
            let here = folder.join(m.video.file_name().unwrap_or_default());
            if here.exists() {
                m.video = here;
            }
        }
        if m.title.is_empty() {
            m.title = file
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into();
        }
        Ok(m)
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let beside = self.video.parent() == file.parent();
        let video = match self.video.file_name() {
            Some(name) if beside => Path::new(name),
            _ => &self.video,
        };
        let mut t = format!(
            "{TAG}\ntitle {}\nvideo {}\napproach {}\nsize {}\nperfect {}\nlate {}\nbpm {}\nfirst_beat {}\ndivision {}\n",
            self.title,
            video.display(),
            short(self.approach),
            short(self.size),
            short(self.perfect),
            short(self.late),
            short(self.bpm),
            short(self.first_beat),
            self.division
        );
        // writing to a text in memory never fails
        for (name, v) in [("start", self.start), ("end", self.end)] {
            if v > 0.0 {
                _ = writeln!(t, "{name} {v:.3}");
            }
        }
        for o in &self.orbs {
            _ = match o.kind {
                OrbType::Tap => writeln!(t, "tap {:.4} {:.4} {:.4}", o.time, o.x, o.y),
                OrbType::Hold => {
                    writeln!(t, "hold {:.4} {:.4} {:.4} {:.0}", o.time, o.x, o.y, o.hold)
                }
            };
        }
        crate::files::save(file, t.as_bytes())
    }
}

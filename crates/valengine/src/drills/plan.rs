//! A drill made in the editor, as it is saved: where the player starts and every place where a bot may be. Each round draws some of them.
use crate::math::*;
use crate::spike::{Spike, SpikeSpot};
use std::fmt::Write;
use std::io;
use std::path::{Path, PathBuf};

/// `Crouch`: runs and crouches when it gets there. On a path, `Jump` is only at the end of it, and there is no `Crouch`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenWay {
    #[default]
    Run,
    Walk,
    Jump,
    Crouch,
}

impl OpenWay {
    pub const ALL: [OpenWay; 4] = [OpenWay::Run, OpenWay::Walk, OpenWay::Jump, OpenWay::Crouch];

    fn from_number(n: i32) -> Self {
        Self::ALL[n.clamp(0, 3) as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrillSpot {
    /// Feet.
    pub pos: Vec3,
    /// To where it looks; whoever comes from behind is not seen.
    pub yaw: f32,
    /// Place in `BotGun::ALL`; -1: any of them.
    pub gun: i32,
    /// While it waits.
    pub crouched: bool,
    /// Hides at `pos` and comes out to here when the player can be seen from it.
    pub opens: Option<Vec3>,
    pub way: OpenWay,
    /// Of a defense: where it goes from `pos`, one after the other; it stays at the last one.
    pub path: Vec<Vec3>,
}

impl Default for DrillSpot {
    fn default() -> Self {
        Self {
            pos: Vec3::default(),
            yaw: 0.0,
            gun: 13,
            crouched: false,
            opens: None,
            way: OpenWay::Run,
            path: Vec::new(),
        }
    }
}

impl DrillSpot {
    pub fn looks_from(&self) -> Vec3 {
        self.opens.or(self.path.last().copied()).unwrap_or(self.pos)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrillPlan {
    pub title: String,
    /// One of `regions_of(map)`; empty: others.
    pub site: String,
    /// Name of the map file, without extension.
    pub map: String,
    pub start: Vec3,
    pub yaw: f32,
    /// The bots come to the player, without end; if not, the player goes to them.
    pub defense: bool,
    /// Of an attack with no spike: who waits at a mark never leaves it, only turns, aims and shoots.
    pub still: bool,
    /// Of a defense: bots alive at the same time.
    pub at_once: i32,
    /// Of a defense: seconds from one to the next, more or less.
    pub gap: f32,
    /// 0: no limit; with a spike, it is the spike who says.
    pub seconds: i32,
    /// Already planted: by the player, or by the bots in a defense.
    pub spike: Option<SpikeSpot>,
    /// Of a defense with a spike: how many come in a round; 0: they never stop.
    pub enemies: i32,
    /// Of each 100 places, how many have a bot in a round, the same in every part of the map.
    pub few: i32,
    pub many: i32,
    pub spots: Vec<DrillSpot>,
}

impl Default for DrillPlan {
    fn default() -> Self {
        Self {
            title: "New drill".into(),
            site: String::new(),
            map: String::new(),
            start: Vec3::default(),
            yaw: 0.0,
            defense: false,
            still: false,
            at_once: 3,
            gap: 2.0,
            seconds: 60,
            spike: None,
            enemies: 5,
            few: 60,
            many: 90,
            spots: Vec::new(),
        }
    }
}

fn good(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

impl DrillPlan {
    pub const MOST_SPOTS: usize = 60;
    pub const MOST_BOTS: i32 = 30;
    pub const MOST_STEPS: usize = 24;
    pub const MOST_AT_ONCE: i32 = 10;
    pub const MOST_ENEMIES: i32 = 30;
    pub const LEAST_FUSE: f32 = 5.0;
    /// Marks closer than this are the same place, in different ways: only one of them comes in a round.
    pub const SAME: f32 = 80.0;

    /// Brings what was read to what can be; false: not a drill.
    pub fn settle(&mut self) -> bool {
        if self.map.is_empty() || !good(self.start) || !self.yaw.is_finite() {
            return false;
        }
        if self.title.is_empty() {
            self.title = "Drill".into();
        }
        if !regions_of(&self.map).contains(&self.site.as_str()) {
            self.site.clear();
        }
        self.spike = self
            .spike
            .filter(|s| good(s.pos) && s.yaw.is_finite() && s.seconds.is_finite())
            .map(|s| SpikeSpot {
                seconds: s.seconds.clamp(Self::LEAST_FUSE, Spike::FUSE),
                ..s
            });
        for s in &mut self.spots {
            s.gun = s.gun.clamp(-1, 19);
        }
        self.at_once = self.at_once.clamp(1, Self::MOST_AT_ONCE);
        self.gap = if self.gap.is_finite() {
            self.gap.clamp(0.0, 20.0)
        } else {
            2.0
        };
        self.enemies = self.enemies.clamp(0, Self::MOST_ENEMIES);
        self.seconds = self.seconds.clamp(0, 600);
        self.many = self.many.clamp(1, 100);
        self.few = self.few.clamp(1, self.many);
        true
    }

    pub fn same_place(a: &DrillSpot, b: &DrillSpot) -> bool {
        let near = |p: Vec3, q: Vec3| flat(p, q) < Self::SAME && (p.z - q.z).abs() < 150.0;
        near(a.pos, b.pos) || near(a.looks_from(), b.looks_from())
    }

    /// One mark of each place, the first in this order.
    pub fn places(&self, order: &[usize]) -> Vec<usize> {
        let mut r: Vec<usize> = Vec::new();
        for &i in order {
            if !r
                .iter()
                .any(|&o| Self::same_place(&self.spots[i], &self.spots[o]))
            {
                r.push(i);
            }
        }
        r
    }

    /// Of a round with so many places: the least and the most.
    pub fn bots_of(&self, places: usize) -> (i32, i32) {
        let part = |of100: i32| {
            ((places as f64 * of100 as f64 / 100.0).round() as i32).clamp(1, Self::MOST_BOTS)
        };
        (part(self.few), part(self.many))
    }

    pub fn bots(&self) -> (i32, i32) {
        let all: Vec<usize> = (0..self.spots.len()).collect();
        self.bots_of(self.places(&all).len())
    }

    pub fn full_title(&self) -> String {
        if self.site.is_empty() {
            self.title.clone()
        } else {
            format!("{} - {}", self.site, self.title)
        }
    }

    /// `None`: not a drill.
    pub fn load(file: &Path) -> Option<DrillPlan> {
        Self::read(&String::from_utf8_lossy(&std::fs::read(file).ok()?))
    }

    /// From the text of a file. One thing per line: its name and its values. Unknown lines are skipped, so that an old version opens a
    /// newer file.
    pub fn read(text: &str) -> Option<DrillPlan> {
        let mut lines = text.split('\n');
        if !lines.next()?.starts_with(HEADER) {
            return None;
        }
        let mut p = DrillPlan::default();
        let mut says_site = false;
        for line in lines {
            let line = line.strip_suffix('\r').unwrap_or(line).trim_start();
            let (what, rest) = line
                .split_once(|c: char| c.is_ascii_whitespace())
                .unwrap_or((line, ""));
            let rest = rest.trim_start();
            let mut v = Values(rest.split_ascii_whitespace());
            let text = |to: &mut String| {
                if !rest.is_empty() {
                    *to = rest.into();
                }
            };
            match what {
                "title" => text(&mut p.title),
                "map" => text(&mut p.map),
                "site" => {
                    says_site = true;
                    text(&mut p.site);
                }
                "seconds" => p.seconds = v.next().unwrap_or(0),
                "fill" => {
                    if let (Some(few), Some(many)) = (v.next(), v.next()) {
                        (p.few, p.many) = (few, many);
                    }
                }
                "defense" => {
                    p.defense = true;
                    if let (Some(at_once), Some(gap)) = (v.next(), v.next()) {
                        (p.at_once, p.gap) = (at_once, gap);
                    }
                }
                "still" => p.still = v.next().unwrap_or(0) != 0,
                "enemies" => p.enemies = v.next().unwrap_or(0),
                "spike" => {
                    if let (Some(pos), Some(yaw), Some(seconds)) = (v.place(), v.next(), v.next()) {
                        p.spike = Some(SpikeSpot { pos, yaw, seconds });
                    }
                }
                "start" => {
                    if let (Some(pos), Some(yaw)) = (v.place(), v.next()) {
                        (p.start, p.yaw) = (pos, yaw);
                    }
                }
                "spot" => {
                    if let (Some(pos), Some(yaw), Some(gun), Some(crouched)) =
                        (v.place(), v.next::<f32>(), v.next(), v.next::<i32>())
                        && good(pos)
                        && yaw.is_finite()
                        && p.spots.len() < Self::MOST_SPOTS
                    {
                        p.spots.push(DrillSpot {
                            pos,
                            yaw,
                            gun,
                            crouched: crouched != 0,
                            way: OpenWay::from_number(v.next().unwrap_or(0)), // older files do not have it
                            ..Default::default()
                        });
                    }
                }
                "path" => {
                    if let (Some(s), Some(at)) = (p.spots.last_mut(), v.place())
                        && good(at)
                        && s.path.len() < Self::MOST_STEPS
                    {
                        s.path.push(at);
                    }
                }
                "opens" => {
                    if let (Some(s), Some(at), Some(way)) =
                        (p.spots.last_mut(), v.place(), v.next())
                        && good(at)
                    {
                        s.opens = Some(at);
                        s.way = OpenWay::from_number(way);
                    }
                }
                _ => {}
            }
        }
        // in older files the site is only in the title, as in "A - Main to site"
        if !says_site
            && let Some((site, title)) = p.title.split_once(" - ")
            && !title.is_empty()
            && let Some(region) = regions_of(&p.map)
                .into_iter()
                .find(|r| r.eq_ignore_ascii_case(site))
        {
            p.site = region.into();
            p.title = title.into();
        }
        p.settle().then_some(p)
    }

    /// As the text of a file.
    pub fn write(&self) -> String {
        let p = self;
        let place = |v: Vec3| format!("{:.3} {:.3} {:.3}", v.x, v.y, v.z);
        let mut out = format!(
            "{HEADER}\ntitle {}\nmap {}\nsite {}\nseconds {}\nfill {} {}\n",
            p.title, p.map, p.site, p.seconds, p.few, p.many
        );
        // writing to a text can't fail
        if p.defense {
            _ = writeln!(out, "defense {} {:.3}", p.at_once, p.gap);
        }
        if p.still {
            _ = writeln!(out, "still 1");
        }
        _ = writeln!(out, "start {} {:.3}", place(p.start), p.yaw);
        if let Some(s) = &p.spike {
            _ = writeln!(out, "spike {} {:.3} {:.3}", place(s.pos), s.yaw, s.seconds);
            _ = writeln!(out, "enemies {}", p.enemies);
        }
        for s in &p.spots {
            let (crouched, way) = (s.crouched as i32, s.way as i32);
            _ = writeln!(
                out,
                "spot {} {:.3} {} {crouched} {way}",
                place(s.pos),
                s.yaw,
                s.gun
            );
            for &v in &s.path {
                _ = writeln!(out, "path {}", place(v));
            }
            if let Some(opens) = s.opens {
                _ = writeln!(out, "opens {} {way}", place(opens));
            }
        }
        out
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        crate::files::save(file, self.write().as_bytes())
    }
}

const HEADER: &str = "drill 1";

struct Values<'a>(std::str::SplitAsciiWhitespace<'a>);

impl Values<'_> {
    fn next<T: std::str::FromStr>(&mut self) -> Option<T> {
        self.0.next()?.parse().ok()
    }
    fn place(&mut self) -> Option<Vec3> {
        Some(vec3(self.next()?, self.next()?, self.next()?))
    }
}

/// The parts of a map, as the game calls them: A, B, C, Mid. From the callouts of each map in the game (ECalloutSuperRegion, in
/// <map>_CalloutVolumes), by the name of its file.
pub fn regions_of(map: &str) -> Vec<&'static str> {
    const NO_MID: [&str; 3] = ["Duality", "Canyon", "Jam"]; // Bind, Fracture and Lotus
    const ONLY_TWO: [&str; 11] = [
        "Ascent", "Bonsai", "Duality", "Port", "Foxtrot", "Canyon", "Pitt", "Juliett", "Infinity",
        "Rook", "Plummet",
    ];
    let mut r = vec!["A", "B"];
    if !ONLY_TWO.contains(&map) {
        r.push("C"); // a map nobody wrote here has everything
    }
    if !NO_MID.contains(&map) {
        r.push("Mid");
    }
    r
}

/// A SITE, MID, OTHERS...
pub fn site_title(site: &str) -> String {
    match site.len() {
        0 => "OTHERS".into(),
        1 => site.to_ascii_uppercase() + " SITE",
        _ => site.to_ascii_uppercase(),
    }
}

/// In the order of the letters, Mid and, at the end, the others.
pub fn site_order(site: &str) -> (i32, String) {
    let group = match site.len() {
        0 => 2,
        1 => 0,
        _ => 1,
    };
    (group, site.to_ascii_uppercase())
}

#[derive(Clone, Debug)]
pub struct SavedDrill {
    pub file: PathBuf,
    /// With the site.
    pub title: String,
    pub spots: usize,
    pub defense: bool,
    /// As in `DrillPlan`.
    pub site: String,
    pub name: String,
}

impl SavedDrill {
    /// In words.
    pub fn size(&self) -> String {
        let what = if self.defense { "path" } else { "place" };
        let more = if self.spots == 1 { "" } else { "s" };
        format!("{} {what}{more}", self.spots)
    }
}

/// By site and name.
pub fn saved_drills(folder: &Path, map: &str) -> Vec<SavedDrill> {
    let mut r: Vec<SavedDrill> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|f| f.extension().is_some_and(|e| e == "drill"))
        .filter_map(|file| {
            let p = DrillPlan::load(&file).filter(|p| p.map == map)?;
            Some(SavedDrill {
                file,
                title: p.full_title(),
                spots: p.spots.len(),
                defense: p.defense,
                site: p.site,
                name: p.title,
            })
        })
        .collect();
    r.sort_by_cached_key(|d| {
        (
            site_order(&d.site),
            d.name.to_ascii_uppercase(),
            d.file.clone(),
        )
    });
    r
}

/// A name nobody uses.
pub fn new_drill_file(folder: &Path) -> PathBuf {
    let mut n = 1;
    loop {
        let f = folder.join(format!("drill{n}.drill"));
        if !f.exists() {
            return f;
        }
        n += 1;
    }
}

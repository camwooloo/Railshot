//! What was new in each version. The same files as on GitHub, without how to install.

use crate::look::{self, ORANGE, Palette};
use crate::{pc, update};
use egui::{Galley, Painter, Pos2, vec2};
use std::sync::{Arc, OnceLock};

static FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/notes.rs"));
const SIZE: f32 = 15.0;

pub struct Notes {
    pub version: &'static str,
    parts: Vec<Part>,
}

/// A paragraph, or a point of a list. Its pieces are bold or plain.
#[derive(Debug, PartialEq)]
struct Part {
    point: bool,
    pieces: Vec<(bool, String)>,
}

/// Of this version and those before it, the newest first.
pub fn all() -> &'static [Notes] {
    static ALL: OnceLock<Vec<Notes>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Notes> = FILES.iter().filter(|(v, _)| !update::is_newer(v, pc::VERSION)).map(|(version, text)| Notes { version, parts: read(text) }).collect();
        all.sort_by(|a, b| update::is_newer(b.version, a.version).cmp(&update::is_newer(a.version, b.version)));
        all
    })
}

/// What somebody who had the version `old` doesn't know yet.
pub fn since(old: &str) -> &'static [Notes] {
    let all = all();
    &all[..all.iter().take_while(|n| update::is_newer(n.version, old)).count()]
}

fn read(text: &str) -> Vec<Part> {
    let mut all: Vec<Part> = vec![];
    for block in text.replace('\r', "").split("\n\n") {
        // How to install it is only for the page of the release.
        if block.contains("Railshot-Setup-") {
            continue;
        }
        let mut lines: Vec<(bool, String)> = vec![];
        for l in block.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match (l.strip_prefix("- "), lines.last_mut()) {
                (Some(l), _) => lines.push((true, l.into())),
                (None, Some(last)) => last.1 += &format!(" {l}"),
                (None, None) => lines.push((false, l.trim_start_matches('#').trim_start().into())),
            }
        }
        all.extend(lines.into_iter().map(|(point, l)| Part { point, pieces: pieces(&l) }));
    }
    all
}

/// Bold words between two stars, and links as their words alone.
fn pieces(line: &str) -> Vec<(bool, String)> {
    let mut plain = String::new();
    let mut rest = line;
    while let Some((before, words, after)) = link(rest) {
        plain += before;
        plain += words;
        rest = after;
    }
    plain += rest;
    plain.replace('`', "").split("**").enumerate().filter(|(_, s)| !s.is_empty()).map(|(i, s)| (i % 2 == 1, s.into())).collect()
}

fn link(s: &str) -> Option<(&str, &str, &str)> {
    let (head, after) = s.split_once("](")?;
    let (before, words) = head.rsplit_once('[')?;
    Some((before, words, after.split_once(')')?.1))
}

impl Notes {
    /// The beginning, for one line.
    pub fn short(&self) -> String {
        self.parts.first().map(|p| p.pieces.iter().map(|(_, s)| s.as_str()).collect()).unwrap_or_default()
    }

    /// The points that begin with bold words, as those words and what comes after them.
    pub fn titles(&self) -> Vec<(String, String)> {
        let points = self.parts.iter().filter(|p| p.point && p.pieces.len() > 1 && p.pieces[0].0);
        points
            .map(|p| {
                let rest: String = p.pieces[1..].iter().map(|(_, s)| s.as_str()).collect();
                (p.pieces[0].1.trim_end_matches(':').into(), crate::home::upper(rest.trim()))
            })
            .collect()
    }

    fn laid(&self, p: &Painter, c: &Palette, width: f32) -> (Vec<(bool, f32, Arc<Galley>)>, f32) {
        let mut y = 0.0;
        let mut all = vec![];
        for (i, part) in self.parts.iter().enumerate() {
            let mut job = look::job("", SIZE, 400.0, c.muted, width - if part.point { 20.0 } else { 0.0 });
            job.sections.clear();
            for (bold, s) in &part.pieces {
                let like = look::job(s, SIZE, if *bold { 600.0 } else { 400.0 }, if *bold { c.ink } else { c.muted }, 0.0);
                job.append(s, 0.0, like.sections[0].format.clone());
            }
            if i > 0 {
                y += if part.point && self.parts[i - 1].point { 9.0 } else { 14.0 };
            }
            let g = p.layout_job(job);
            let height = g.size().y;
            all.push((part.point, y, g));
            y += height;
        }
        (all, y)
    }

    pub fn height(&self, p: &Painter, c: &Palette, width: f32) -> f32 {
        self.laid(p, c, width).1
    }

    pub fn paint(&self, p: &Painter, c: &Palette, at: Pos2, width: f32) {
        for (point, y, g) in self.laid(p, c, width).0 {
            let to = at + vec2(if point { 20.0 } else { 0.0 }, y);
            if point {
                p.circle_filled(at + vec2(5.0, y + SIZE * 0.68), 3.0, ORANGE);
            }
            p.galley(to, g, c.muted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_version_has_notes_and_they_come_first() {
        assert_eq!(all()[0].version, pc::VERSION, "installer/notes/v{}.md is missing", pc::VERSION);
        assert!(all().windows(2).all(|w| update::is_newer(w[0].version, w[1].version)));
        for n in all() {
            let text: String = n.parts.iter().flat_map(|p| &p.pieces).map(|p| p.1.as_str()).collect();
            assert!(text.len() > 40, "{} has no notes", n.version);
            for odd in ["Setup", "unknown publisher", "**", "](", "http"] {
                assert!(!text.contains(odd), "{} shows '{odd}'", n.version);
            }
        }
    }

    #[test]
    fn only_what_is_new_since_then() {
        let of = |old| since(old).iter().map(|n| n.version).collect::<Vec<_>>();
        assert!(of(pc::VERSION).is_empty() && of("999.0.0").is_empty());
        assert!(of("0.2.0").ends_with(&["0.3.1", "0.3.0"]));
        assert_eq!(of("0.0.1").len(), all().len());
    }

    #[test]
    fn marks_become_bold_words_and_points() {
        let all = read("Hello [there](https://x.y/z), `you`.\r\n\r\n- **One:** first\n  and more\n- two\n\nGet `Railshot-Setup-1.exe`.\nNot signed.");
        let part = |point, pieces: &[(bool, &str)]| Part { point, pieces: pieces.iter().map(|(b, s)| (*b, s.to_string())).collect() };
        assert_eq!(all, [part(false, &[(false, "Hello there, you.")]), part(true, &[(true, "One:"), (false, " first and more")]), part(true, &[(false, "two")])]);
    }
}

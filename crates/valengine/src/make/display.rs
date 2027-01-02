//! Writes Game.hud, everything that is drawn over the picture, and the pictures of the Collection.
use super::Writer;
use super::map::picture;
use super::weapon::{Heard, heard};
use crate::ui::game::art::HudPack;

/// A picture as it is shown, with its name.
pub struct Drawing {
    pub name: String,
    /// It holds numbers, not a picture.
    pub linear: bool,
    pub w: u32,
    pub h: u32,
    /// Red, green, blue and alpha.
    pub rgba: Vec<u8>,
}

/// `letters`: the fonts Light, Regular, Medium, Bold and Title. `sounds`: one for each of `HudSound`, in that order.
pub fn write_display(all: &[Drawing], letters: &[(&str, &[u8])], sounds: &[Heard]) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(HudPack::VERSION).int(all.len());
    for d in all {
        let t = picture(d.w, d.h, false, &d.rgba);
        o.text(&d.name).flag(d.linear).int(t.format as usize);
        o.int(d.w as usize).int(d.h as usize).int(t.mips.len());
        t.mips.iter().for_each(|m| _ = o.list(m));
    }
    o.int(letters.len());
    for (name, font) in letters {
        o.text(name).list(font);
    }
    o.int(sounds.len());
    sounds.iter().for_each(|s| heard(&mut o, s));
    o.0
}

/// The pictures of the skins on one weapon, each by the path of its color.
pub fn write_icons(all: &[Drawing]) -> Vec<u8> {
    const OPEN: usize = 87;
    let (mut o, mut pictures) = (Writer::default(), Vec::<u8>::new());
    o.many(b"TRI1").int(all.len());
    for d in all {
        let from = pictures.len() as u64;
        o.text(&d.name).int(OPEN).int(d.w as usize);
        o.int(d.h as usize)
            .one(from as u32)
            .one((from >> 32) as u32);
        o.int(d.rgba.len());
        pictures.extend(
            d.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[2], p[1], p[0], p[3]]),
        );
    }
    o.0.extend(pictures);
    o.0
}

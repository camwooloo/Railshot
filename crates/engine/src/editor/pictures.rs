//! Small pictures of models for the cards: those of the building blocks come with the engine, the others are taken on the stage.

use super::widgets::Texture;
use crate::doc::Doc;
use crate::render::Image;
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

/// The pictures of all blocks in one file, row by row, and their names in the same order.
const BLOCKS: &[u8] = include_bytes!("../../art/blocks.jpg");
const NAMES: &str = include_str!("../../art/blocks.txt");
/// The width and height of each of them.
const SIDE: u32 = 192;
const ACROSS: u32 = 12;
/// Of the ones taken on the stage.
const OWN: u32 = 256;

#[derive(Default)]
pub struct Pictures {
    /// None where there is nothing, so that the disk is only asked once.
    all: HashMap<String, Option<TextureHandle>>,
    blocks: Option<image::RgbImage>,
    /// Blocks that were photographed for the file above.
    taken: HashMap<String, image::RgbImage>,
}

/// Pictures belong to this computer and not to the project.
fn file(doc: &Doc, name: &str) -> PathBuf {
    let mut h = DefaultHasher::new();
    (&doc.root, name).hash(&mut h);
    railshot_front::pc::home().join("pictures").join(format!("{:016x}.png", h.finish()))
}

fn texture(ctx: &egui::Context, name: &str, i: &image::RgbImage) -> TextureHandle {
    let i = ColorImage::from_rgb([i.width() as usize, i.height() as usize], i);
    ctx.load_texture(name, i, TextureOptions::LINEAR)
}

impl Pictures {
    /// Keep the middle of a large picture of this model.
    pub fn keep(&mut self, ctx: &egui::Context, doc: &Doc, name: &str, image: Image) {
        let side = image.width.min(image.height);
        let (x, y) = ((image.width - side) / 2, (image.height - side) / 2);
        let Some(all) = image::RgbaImage::from_raw(image.width, image.height, image.rgba) else { return };
        let cut = image::imageops::crop_imm(&all, x, y, side, side).to_image();
        let small = image::imageops::thumbnail(&image::DynamicImage::ImageRgba8(cut).to_rgb8(), OWN, OWN);
        if let Some(block) = name.strip_prefix(crate::kit::PREFIX) {
            self.taken.insert(block.split('/').next().unwrap_or(block).into(), small);
            return;
        }
        let to = file(doc, name);
        // Without a place to keep it, it is still there until the program closes.
        if let Some(folder) = to.parent() {
            let _ = std::fs::create_dir_all(folder).and_then(|_| small.save(&to).map_err(std::io::Error::other));
        }
        self.all.insert(name.into(), Some(texture(ctx, name, &small)));
    }

    /// Put the pictures that were just taken into the files that come with the engine.
    pub fn write_blocks(&self, names: &[&str]) -> Result<(), String> {
        let mut sheet = image::RgbImage::new(ACROSS * SIDE, (names.len() as u32).div_ceil(ACROSS) * SIDE);
        for (i, n) in names.iter().enumerate() {
            let small = self.taken.get(*n).ok_or_else(|| format!("{n} has no picture"))?;
            let small = image::imageops::resize(small, SIDE, SIDE, image::imageops::FilterType::Triangle);
            image::imageops::replace(&mut sheet, &small, (i as u32 % ACROSS * SIDE) as i64, (i as u32 / ACROSS * SIDE) as i64);
        }
        let art = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/art"));
        let mut file = std::fs::File::create(art.join("blocks.jpg")).map_err(|e| e.to_string())?;
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 86).encode_image(&sheet).map_err(|e| e.to_string())?;
        std::fs::write(art.join("blocks.txt"), names.join("\n") + "\n").map_err(|e| e.to_string())
    }

    pub fn get(&mut self, ctx: &egui::Context, doc: &Doc, name: &str) -> Option<Texture> {
        if !self.all.contains_key(name) {
            let t = match name.strip_prefix(crate::kit::PREFIX) {
                Some(block) => self.block(block.split('/').next().unwrap_or(block)).map(|i| texture(ctx, name, &i)),
                None => image::open(file(doc, name)).ok().map(|i| texture(ctx, name, &i.to_rgb8())),
            };
            self.all.insert(name.into(), t);
        }
        self.all[name].as_ref().map(|t| (t.id(), t.resolution_vec2()))
    }

    fn block(&mut self, name: &str) -> Option<image::RgbImage> {
        let i = NAMES.lines().position(|n| n == name)? as u32;
        if self.blocks.is_none() {
            self.blocks = image::load_from_memory(BLOCKS).ok().map(|i| i.to_rgb8());
        }
        let all = self.blocks.as_ref()?;
        let (x, y) = (i % ACROSS * SIDE, i / ACROSS * SIDE);
        (x + SIDE <= all.width() && y + SIDE <= all.height()).then(|| image::imageops::crop_imm(all, x, y, SIDE, SIDE).to_image())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_has_a_picture() {
        let mut p = Pictures::default();
        for b in crate::kit::all().filter(|b| !b.theme.is_empty()) {
            assert!(p.block(b.name).is_some(), "{} has no picture. CLAUDE.md says how to take it", b.name);
        }
    }
}

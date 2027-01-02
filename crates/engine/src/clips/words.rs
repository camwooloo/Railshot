//! Words that lie over a clip: a title, and what is before and what is after.

use crate::menu::photo;
use crate::render::Image;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, pos2, vec2};
use image::{Rgba, RgbaImage};

/// A picture that lets through what is behind it: how much of that stays, and what is added, for each pixel.
pub struct Over {
    from: (u32, u32),
    size: (u32, u32),
    keep: Vec<u8>,
    add: Vec<[u8; 3]>,
}

impl Over {
    /// `height` is that of the clip. The small pictures of a clip have no title, because it stands beside them there.
    pub fn new(clip: (u32, u32), title: &str, corner: Option<&str>) -> Self {
        // Painted over black and over white, which tells how much it covers.
        let paint = |behind: u8| {
            let back = RgbaImage::from_pixel(clip.0, clip.1, Rgba([behind, behind, behind, 255]));
            photo::take(clip, Some(&back), |ui| draw(ui, clip, title, corner))
        };
        let (black, white) = (paint(0), paint(255));
        let (mut low, mut high) = (clip, (0, 0));
        let covers = |x: u32, y: u32| black.get_pixel(x, y).0[..3].iter().any(|v| *v > 0) || white.get_pixel(x, y).0[..3].iter().any(|v| *v < 255);
        for (x, y) in (0..clip.1).flat_map(|y| (0..clip.0).map(move |x| (x, y))).filter(|(x, y)| covers(*x, *y)) {
            (low, high) = ((low.0.min(x), low.1.min(y)), (high.0.max(x + 1), high.1.max(y + 1)));
        }
        let size = (high.0.saturating_sub(low.0), high.1.saturating_sub(low.1));
        let all = || (0..size.1).flat_map(|y| (0..size.0).map(move |x| (low.0 + x, low.1 + y)));
        let keep = all().map(|(x, y)| white.get_pixel(x, y).0[1].saturating_sub(black.get_pixel(x, y).0[1])).collect();
        let add = all().map(|(x, y)| { let p = black.get_pixel(x, y).0; [p[0], p[1], p[2]] }).collect();
        Self { from: low, size, keep, add }
    }

    /// `strength` fades it in and out.
    pub fn put(&self, on: &mut Image, strength: f32) {
        let k = (strength.clamp(0.0, 1.0) * 256.0) as u32;
        if k == 0 {
            return;
        }
        for (i, (keep, add)) in self.keep.iter().zip(&self.add).enumerate() {
            let (x, y) = (self.from.0 + i as u32 % self.size.0, self.from.1 + i as u32 / self.size.0);
            if x >= on.width || y >= on.height {
                continue;
            }
            let at = ((y * on.width + x) * 4) as usize;
            for c in 0..3 {
                let old = on.rgba[at + c] as u32;
                let new = (old * *keep as u32 / 255 + add[c] as u32).min(255);
                on.rgba[at + c] = ((old * (256 - k) + new * k) >> 8) as u8;
            }
        }
    }
}

fn draw(ui: &mut egui::Ui, (width, height): (u32, u32), title: &str, corner: Option<&str>) {
    let p = ui.painter();
    let (w, h) = (width as f32, height as f32);
    let edge = h * 0.05;
    if let Some(word) = corner {
        let now = word == AFTER;
        let (ink, fill) = if now { (Color32::from_rgb(40, 14, 2), Color32::from_rgb(255, 138, 61)) } else { (Color32::WHITE, Color32::from_black_alpha(170)) };
        let size = h * 0.034;
        let g = p.layout_no_wrap(word.into(), FontId::proportional(size), ink);
        let r = Rect::from_min_size(pos2(edge, edge), g.size() + vec2(size * 1.5, size * 0.8));
        p.rect_filled(r, CornerRadius::same((r.height() * 0.5) as u8), fill);
        p.galley(r.center() - g.size() * 0.5, g, ink);
    }
    if !title.is_empty() {
        let size = h * 0.042;
        let g = p.layout(title.into(), FontId::proportional(size), Color32::WHITE, w * 0.8);
        let at = pos2(edge, h - edge - g.size().y);
        // Dark behind it, so that it can be read over snow too.
        let steps = 40;
        let top = at.y - size * 1.8;
        for i in 0..steps {
            let (a, b) = (top + (h - top) * i as f32 / steps as f32, top + (h - top) * (i + 1) as f32 / steps as f32);
            p.rect_filled(Rect::from_min_max(pos2(0.0, a.round()), pos2(w, b.round())), 0.0, Color32::from_black_alpha((i as f32 / steps as f32 * 165.0) as u8));
        }
        p.text(at, Align2::LEFT_TOP, "", FontId::proportional(size), Color32::WHITE);
        p.galley(at, g, Color32::WHITE);
    }
}

pub const BEFORE: &str = "Before";
pub const AFTER: &str = "After";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_lie_over_the_picture_and_leave_the_rest() {
        let over = Over::new((640, 360), "A watchtower on the hill", Some(AFTER));
        let grey = || Image { width: 640, height: 360, rgba: [90, 90, 90, 255].repeat(640 * 360) };
        let mut i = grey();
        over.put(&mut i, 0.0);
        assert!(i.rgba == grey().rgba);
        over.put(&mut i, 1.0);
        let at = |x: usize, y: usize| &i.rgba[(y * 640 + x) * 4..][..3];
        assert_eq!(at(320, 150), [90, 90, 90], "nothing in the middle");
        assert!(i.rgba.chunks_exact(4).any(|p| p[0] > 240 && p[2] > 240), "the title");
        assert!(i.rgba.chunks_exact(4).any(|p| p[0] > 240 && p[2] < 80), "the word in the corner");
    }
}

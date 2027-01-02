//! The flat drawings of the rhythm mode: the video, the orbs of the editor (the ones of the game are in `render::space`) and their points.
use crate::app::hud_style::{GOLD, HudStyle};
use crate::rhythm::beatmap::{Beatmap, Orb, OrbType};
use crate::rhythm::game::{Judgement, OrbState, VIDEO_ASPECT};
use crate::ui::list::{At, Color, List, Material, WHITE, rgba};
use crate::video::VideoPlayer;
use std::f32::consts::{FRAC_PI_2, TAU};
use wgpu::TextureView;

/// Seconds.
const FADE_IN: f64 = 0.3;
const FADE_OUT: f64 = 0.18;
const POINTS_LAST: f64 = 0.75;
/// The timing ring starts this many times larger than the orb.
const FAR_RING: f32 = 2.6;

/// Rectangle where the video appears.
#[derive(Clone, Copy)]
pub struct VideoArea {
    pub pos: At,
    pub size: At,
}

impl VideoArea {
    pub fn at(&self, x: f32, y: f32) -> At {
        [
            self.pos[0] + self.size[0] * x,
            self.pos[1] + self.size[1] * y,
        ]
    }

    /// Fills it with a picture, without the parts left out at each side.
    pub fn show(&self, to: &mut List, picture: &TextureView, cut: [f32; 2]) {
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let p = corners.map(|(x, y)| self.at(x, y));
        let uv = (cut, [1.0 - cut[0], 1.0 - cut[1]]);
        to.picture(picture, p, uv, WHITE, &Material::default(), None);
    }
}

fn white(alpha: f32) -> Color {
    rgba(255, 255, 255, (255.0 * alpha.clamp(0.0, 1.0)) as u8)
}

/// A line that can be seen over a white video too.
fn ring(to: &mut List, c: At, r: f32, thick: f32, alpha: f32) {
    to.circle(c, r, rgba(0, 0, 0, (90.0 * alpha) as u8), 0, thick * 2.0);
    to.circle(c, r, white(alpha), 0, thick);
}

/// Won by the orb, for a moment.
pub fn draw_points(
    to: &mut List,
    style: &HudStyle,
    area: &VideoArea,
    o: &Orb,
    s: &OrbState,
    time: f64,
) {
    if matches!(s.result, Judgement::None | Judgement::Miss) {
        return;
    }
    let f = ((time - s.done_at) / POINTS_LAST) as f32;
    if !(0.0..=1.0).contains(&f) {
        return;
    }
    let height = area.size[1];
    let alpha = (255.0 * ((1.0 - f) * 2.5).min(1.0)) as u32;
    let color = if s.result == Judgement::Perfect {
        GOLD
    } else {
        WHITE
    };
    let color = color & 0x00FF_FFFF | alpha << 24;
    let c = area.at(o.x, o.y);
    let at = [c[0], c[1] - height * 0.025 * f];
    let text = s.points.to_string();
    style.draw(to, style.number, at, height * 0.07, color, &text);
}

/// What the video loses at each side, from 0 to 1.
pub fn video_cut(video: &VideoPlayer) -> [f32; 2] {
    let wide = video.aspect() / VIDEO_ASPECT;
    if wide > 1.0 {
        [(1.0 - 1.0 / wide) / 2.0, 0.0]
    } else {
        [0.0, (1.0 - wide) / 2.0]
    }
}

/// Fills the area; a video that is not 16:9 loses its borders instead of leaving gaps.
pub fn draw_video(to: &mut List, area: &VideoArea, video: &VideoPlayer) {
    match video.image() {
        Some(i) => area.show(to, &i, video_cut(video)),
        None => to.rect(area.pos, area.at(1.0, 1.0), rgba(12, 12, 16, 255)),
    }
}

/// As the editor shows them.
pub fn is_visible(map: &Beatmap, o: &Orb, time: f64) -> bool {
    time >= o.time - f64::from(map.approach / 1000.0) && time <= o.end() + FADE_OUT
}

fn draw_orb(to: &mut List, area: &VideoArea, map: &Beatmap, o: &Orb, time: f64) {
    let approach = f64::from(map.approach / 1000.0);
    let appears = o.time - approach;
    let c = area.at(o.x, o.y);
    let height = area.size[1];
    let r = map.size * height;
    let line = (height * 0.0042).max(1.5);
    let mut alpha = ((time - appears) / FADE_IN.min(approach * 0.5)).clamp(0.0, 1.0) as f32;
    if time > o.end() {
        alpha = (1.0 - (time - o.end()) / FADE_OUT) as f32;
    }
    if alpha <= 0.0 {
        return;
    }
    to.disc(c, r, rgba(0, 0, 0, (70.0 * alpha) as u8), 0);
    ring(to, c, r, line, alpha);
    if o.kind == OrbType::Hold {
        ring(to, c, r * 0.72, line * 0.6, alpha * 0.8);
        if time >= o.time && time <= o.end() {
            let done = ((time - o.time) / f64::from(o.hold / 1000.0)).clamp(0.0, 1.0) as f32;
            to.disc(c, r * 0.72, white(0.35), 0);
            let turn = (-FRAC_PI_2, -FRAC_PI_2 + TAU * done);
            to.arc_line(c, r * 0.86, turn, 64, rgba(255, 214, 92, 255), r * 0.2);
        }
    }
    if time < o.time {
        let left = ((o.time - time) / approach) as f32;
        let far = r * (1.0 + (FAR_RING - 1.0) * left);
        ring(to, c, far, line * 0.8, alpha * 0.9);
    }
}

/// The next one to shoot stays on top.
pub fn draw_orbs(to: &mut List, area: &VideoArea, map: &Beatmap, time: f64) {
    for o in map.orbs.iter().rev().filter(|o| is_visible(map, o, time)) {
        draw_orb(to, area, map, o, time);
    }
}

//! What players see of a game besides the game itself: its name and icon while it starts, and a small menu with Escape.

use super::{Shipped, icon};
use egui::{Align2, Color32, Key, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use railshot_front::look::{self, DARK, Kind, icon as icons};

/// What a player has pressed in the menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Resume,
    Restart,
    Full,
    Quit,
}

pub struct Face {
    pub game: Shipped,
    icon: image::RgbaImage,
    picture: Option<egui::TextureHandle>,
    /// The menu is open, and the game stands still.
    pub menu: bool,
}

impl Face {
    pub fn new(game: Shipped) -> Result<Self, String> {
        let icon = icon(&game.root, &game.project)?;
        Ok(Self { game, icon, picture: None, menu: false })
    }

    /// An exported game has its icon in the program. While trying it out, the window gets it from here.
    pub fn dress(&self, window: &winit::window::Window) {
        let small = image::imageops::resize(&self.icon, 64, 64, image::imageops::FilterType::Lanczos3);
        if let Ok(i) = winit::window::Icon::from_rgba(small.into_raw(), 64, 64) {
            window.set_window_icon(Some(i.clone()));
            #[cfg(windows)]
            winit::platform::windows::WindowExtWindows::set_taskbar_icon(window, Some(i));
        }
    }

    fn picture(&mut self, ui: &Ui, r: Rect) {
        let i = &self.icon;
        let t = self.picture.get_or_insert_with(|| {
            let c = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
            ui.ctx().load_texture("game icon", c, egui::TextureOptions::LINEAR)
        });
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// While the graphics card gets ready.
    pub fn starting(&mut self, ui: &mut Ui) {
        let all = ui.ctx().content_rect();
        let at = all.center() - vec2(0.0, 40.0);
        let p = ui.painter().clone();
        p.rect_filled(all, 0.0, Color32::from_rgb(0x0c, 0x0c, 0x0e));
        let [r, g, b] = self.game.project.color.0;
        look::glow(&p, at, 320.0, Color32::from_rgb(r, g, b), 0.22);
        self.picture(ui, Rect::from_center_size(at, Vec2::splat(128.0)));
        look::text(&p, pos2(at.x, at.y + 104.0), Align2::CENTER_CENTER, &self.game.project.name, 26.0, 600.0, DARK.ink);
        let time = ui.input(|i| i.time);
        look::arc(&p, pos2(at.x, at.y + 156.0), 11.0, (time * 0.9).fract() as f32, 0.7, Stroke::new(2.5, Color32::from_gray(0xa9)));
        ui.ctx().request_repaint();
    }

    /// The menu over the game.
    pub fn show(&mut self, ui: &mut Ui) -> Option<Press> {
        let (c, all) = (DARK, ui.ctx().content_rect());
        let p = ui.painter().clone();
        ui.interact(all, ui.scope_id().with("behind"), Sense::click());
        p.rect_filled(all, 0.0, Color32::from_black_alpha(150));
        let r = Rect::from_center_size(all.center(), vec2(340.0, 396.0));
        look::shadow(&p, &c, r, 32.0, 30, 80, 0.3);
        p.rect_filled(r, look::round(32.0), c.panel);
        self.picture(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 62.0), Vec2::splat(64.0)));
        let words = look::galley(&p, &self.game.project.name, 20.0, 600.0, c.ink, r.width() - 48.0);
        p.galley(pos2(r.center().x - words.size().x * 0.5, r.top() + 106.0), words, c.ink);
        let mut done = None;
        for (i, (what, name, path)) in [(Press::Resume, "Go on", icons::PLAY), (Press::Restart, "Start again", icons::AGAIN), (Press::Full, "Full screen", icons::FRAME), (Press::Quit, "Quit", icons::CLOSE)].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + 24.0, r.top() + 152.0 + i as f32 * 56.0), vec2(r.width() - 48.0, 48.0));
            let mut place = ui.new_child(egui::UiBuilder::new().max_rect(q));
            if crate::editor::widgets::wide(&mut place, &c, name, Some(path), if i == 0 { Kind::Hot } else { Kind::Plain }) {
                done = Some(what);
            }
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            done = done.or(Some(Press::Resume));
        }
        done
    }
}

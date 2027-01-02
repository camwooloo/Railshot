//! Colours, letters, icons and the few shapes that every window of this program is made of.

use egui::epaint::RectShape;
use egui::epaint::text::VariationCoords;
use egui::text::LayoutJob;
use egui::{Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use resvg::{tiny_skia, usvg};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x4b, 0x12);
/// Orange for thin lines on black.
pub const HOT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x38);
/// Letters on orange.
pub const EMBER: Color32 = Color32::from_rgb(0x14, 0x0a, 0x06);
pub const GREEN: Color32 = Color32::from_rgb(0x1f, 0x9d, 0x57);

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The background goes from the first to the second, from corner to corner.
    pub ground: [Color32; 2],
    pub panel: Color32,
    /// Fields and tiles on a panel.
    pub fill: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub dots: Color32,
    /// The black tiles behind icons, and the inside of the dials.
    pub tile: Color32,
    /// The main button and what is written on it.
    pub main: Color32,
    pub on_main: Color32,
    pub main_icon: Color32,
    /// How strong the glow at the edge is, and how dark shadows are.
    pub glow: f32,
    pub shade: f32,
}

const fn grey(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

pub const LIGHT: Palette = Palette {
    dark: false,
    ground: [grey(0xf6), Color32::from_rgb(0xe3, 0xe3, 0xe6)],
    panel: grey(0xff),
    fill: Color32::from_rgb(0xf2, 0xf2, 0xf3),
    ink: grey(0x14),
    muted: Color32::from_rgb(0x60, 0x60, 0x66),
    dots: Color32::from_rgb(0xcf, 0xcf, 0xd4),
    tile: grey(0x10),
    main: grey(0x10),
    on_main: grey(0xff),
    main_icon: HOT,
    glow: 0.26,
    shade: 1.0,
};

pub const DARK: Palette = Palette {
    dark: true,
    ground: [Color32::from_rgb(0x18, 0x18, 0x1a), Color32::from_rgb(0x0c, 0x0c, 0x0e)],
    panel: Color32::from_rgb(0x1c, 0x1c, 0x1f),
    fill: Color32::from_rgb(0x2a, 0x2a, 0x2e),
    ink: Color32::from_rgb(0xf7, 0xf2, 0xee),
    muted: Color32::from_rgb(0xa9, 0xa9, 0xb0),
    dots: Color32::from_rgb(0x4a, 0x4a, 0x50),
    tile: Color32::from_rgb(0x0b, 0x0b, 0x0c),
    main: ORANGE,
    on_main: EMBER,
    main_icon: EMBER,
    glow: 0.30,
    shade: 3.0,
};

/// Icons, drawn with one line in a field of 24 by 24.
pub mod icon {
    pub const SCENE: &str = "M3 17l6-9 4 6 3-4 5 7zM3 20h18M17 6.5a1.5 1.5 0 1 0 .01 0";
    pub const PEOPLE: &str = "M12 4a4 4 0 1 0 .01 0M4 21c.6-4.5 3.8-7 8-7s7.4 2.5 8 7";
    pub const LOOK: &str = "M12 3a9 9 0 1 0 0 18c1.8 0 2-1.2 1.4-2.3-.8-1.5.1-2.7 1.8-2.7H18a3 3 0 0 0 3-3c0-5.5-4-10-9-10zM7.5 11h.01M11 7.5h.01M15.5 8.5h.01";
    pub const GRAPHICS: &str = "M3 4.500h18v12H3zM8.500 20.500h7M12 16.500v4M6.500 13.500l3.500-4.500 2.500 3 1.500-1.500 3.500 3M16 7.800a.8.8 0 1 0 .01 0";
    pub const BLOCKS: &str = "M4 4h7v7H4zM13 13h7v7h-7zM4 13h7v7H4zM13 7.5l3.5-3.5L20 7.5 16.5 11z";
    pub const MAP: &str = "M3 6l6-2.500 6 2.500 6-2.500v14.500l-6 2.500-6-2.500-6 2.500zM9 3.500v14.500M15 6v14.500";
    pub const LAND: &str = "M2.500 18l5.500-9 3.500 5 3-4.500L21.500 18M2.500 21.500c4-2 6 1 10 0s5-1.500 9 0M8 9l1.500 4";
    pub const RAISE: &str = "M3 20c4 0 5-7 9-7s5 7 9 7M12 9V3M9 5.500L12 3l3 2.500";
    pub const LOWER: &str = "M3 13c4 0 5 7 9 7s5-7 9-7M12 3v7M9 7.500l3 2.500 3-2.500";
    pub const SMOOTH: &str = "M3 9c3-4 6-4 9 0s6 4 9 0M3 16c3-2 6-2 9 0s6 2 9 0";
    pub const LEVEL: &str = "M3 17h18M6 17V9h12v8M9 5h6";
    pub const ROUGH: &str = "M3 17l2.500-5 2.500 3 2.500-8 3 7 2.500-4 2 4 3-3M3 20.500h18";
    pub const BRUSH: &str = "M20 4c-5 1.500-9 5-10.500 9l2 2C15.500 13.500 18.500 9 20 4zM9 13.500c-3 0-3.500 2-3.500 3.500S4.500 19.500 3 20c3.500 1.500 8 .5 8-4z";
    pub const ROAD: &str = "M8 3L4 21M16 3l4 18M12 4v3M12 10.500v3M12 17v3";
    pub const PLANT: &str = "M12 21V10M12 13c0-4 3-7 8-7 0 5-3 7-8 7zM12 16c0-3-2.500-5-7-5 0 4 3 5 7 5z";
    pub const MENUS: &str = "M3 5h18v14H3zM7 9h6M7 12.500h10M7 16h4";
    pub const MUSIC: &str = "M9 18V5l11-2v13M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM20 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z";
    pub const FILM: &str = "M3 7h12v10H3zM15 11l6-3.500v9L15 13M6 10h.01";
    pub const KEYS: &str = "M4 6.500h16a1.500 1.500 0 0 1 1.500 1.500v8a1.500 1.500 0 0 1-1.500 1.500H4A1.500 1.500 0 0 1 2.500 16V8A1.500 1.500 0 0 1 4 6.500zM6.500 10.500h.01M10.200 10.500h.01M13.800 10.500h.01M17.500 10.500h.01M8 14h8";
    pub const SCRIPT: &str = "M8 7l-5 5 5 5M16 7l5 5-5 5M13.5 4l-3 16";
    pub const IMPORT: &str = "M12 3v12M7.5 10.5L12 15l4.500-4.500M4 17v3h16v-3";
    pub const TESTS: &str = "M9 3h6M10 3v6l-5.5 9.5A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.5-2.5L14 9V3M7.5 15h9";
    pub const GAMES: &str = "M7 8h10a5 5 0 0 1 4.5 6.5c-.8 3-3.5 3-5 .5H7.5c-1.5 2.5-4.2 2.5-5-.5A5 5 0 0 1 7 8zM8 10.5v3M6.5 12h3M16 12h.01";
    pub const AGAIN: &str = "M4 12a8 8 0 1 1 2.500 5.800M4 12V6.500M4 12h5.500";
    pub const UNDO: &str = "M9 5L4 10l5 5M4 10h10a6 6 0 0 1 0 12h-3";
    pub const REDO: &str = "M15 5l5 5-5 5M20 10H10a6 6 0 0 0 0 12h3";
    pub const SAVE: &str = "M5 4h11l4 4v12H4V5a1 1 0 0 1 1-1zM8 4v5h7V4M8 20v-6h8v6";
    pub const POINTER: &str = "M6 3.500l12.500 7.500-5.500 1.500L10 18z";
    pub const MOVE: &str = "M12 3v18M3 12h18M9.500 5.500L12 3l2.500 2.500M9.500 18.500L12 21l2.500-2.500M5.500 9.500L3 12l2.500 2.500M18.500 9.500L21 12l-2.500 2.500";
    pub const TURN: &str = "M20 12a8 8 0 1 1-2.500-5.800M20 3v5h-5";
    pub const SIZE: &str = "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7";
    pub const MAGNET: &str = "M5 4v8a7 7 0 0 0 14 0V4h-4.500v8a2.500 2.500 0 0 1-5 0V4zM5 8h4.500M14.500 8H19";
    pub const GLOBE: &str = "M12 3a9 9 0 1 0 .01 0M3 12h18M12 3c3 3 3.500 6 3.500 9s-.500 6-3.500 9c-3-3-3.500-6-3.500-9S9 6 12 3z";
    pub const CUBE: &str = "M12 3l8 4.500v9L12 21l-8-4.500v-9zM4 7.500l8 4.500 8-4.500M12 12v9";
    pub const BOX: &str = "M3.500 8h17v11.500h-17zM3.500 8L6 4.500h12L20.500 8M9.500 8v4h5V8";
    pub const BALL: &str = "M12 3.500a8.500 8.500 0 1 0 .01 0M5 9.500c4 2.500 10 2.500 14 0";
    pub const TUBE: &str = "M5 6.500C5 4 19 4 19 6.500v11c0 2.500-14 2.500-14 0zM5 6.500C5 9 19 9 19 6.500";
    pub const GEM: &str = "M12 2.500l6 7-6 12-6-12zM6 9.500h12M12 2.500v19";
    pub const ROCK: &str = "M4 17l3-8 6-4 6 5 1.500 7-3.500 3H7zM7 9l5 4 7-3M12 13l-1 7";
    pub const LAMP: &str = "M9 17.500c0-2-3-3.500-3-7.500a6 6 0 0 1 12 0c0 4-3 5.500-3 7.500zM9.500 21h5";
    pub const LOCK: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
    pub const HIDDEN: &str = "M4 4l16 16M9.500 6A9.500 9.500 0 0 1 12 5.500C18 5.500 21.500 12 21.500 12a17 17 0 0 1-3 3.700M6 8a17 17 0 0 0-3.500 4S6 18.500 12 18.500c1.500 0 2.800-.4 4-1";
    pub const DICE: &str = "M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM8.500 8.500h.01M15.500 8.500h.01M12 12h.01M8.500 15.500h.01M15.500 15.500h.01";
    pub const DOWN: &str = "M5 9l7 7 7-7";
    pub const HAIR: &str = "M5 20c-1-9 1-16 7-16s8 7 7 16M8 11c4 0 6-2 7-4 .5 3 1.500 4 1.500 4";
    pub const SHIRT: &str = "M8 4L3 7l2 4 2-1v10h10V10l2 1 2-4-5-3c-1 2.500-7 2.500-8 0z";
    pub const SHIELD: &str = "M12 3l7.500 2.500v6c0 4.500-3 8-7.500 9.500-4.500-1.500-7.500-5-7.500-9.500v-6z";
    pub const BODY: &str = "M12 3a2.500 2.500 0 1 0 .01 0M6 9.500h12M12 9.500V15M12 15l-3.500 6M12 15l3.500 6";
    pub const MOTION: &str = "M14.500 3.200a1.700 1.700 0 1 0 .01 0M6 10.500l4-3 3.500 1.500 1.500 3 3.500 1M11.500 8.500L9.500 14l4 2.500.5 5M9.300 14.500L7.500 18H3.500";
    pub const PAUSE: &str = "M8 5v14M16 5v14";
    pub const STOP: &str = "M6.500 6.500h11v11h-11z";
    pub const LOOP: &str = "M4 11V9.500A3.500 3.500 0 0 1 7.500 6H19M16 3l3 3-3 3M20 13v1.500a3.500 3.500 0 0 1-3.500 3.500H5M8 21l-3-3 3-3";
    pub const FRAME: &str = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5";
    pub const MORE: &str = "M5 12h.01M12 12h.01M19 12h.01";
    pub const SPLIT: &str = "M12 3v18M4 6h5M4 12h5M4 18h5M15 6h5v12h-5";
    pub const PLUS: &str = "M12 5v14M5 12h14";
    pub const CLOSE: &str = "M6 6l12 12M18 6L6 18";
    pub const SEARCH: &str = "M10.5 4a6.5 6.5 0 1 0 .01 0M15.5 15.5L20 20";
    pub const PLAY: &str = "M7 4.5v15l12-7.5z";
    pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
    pub const RIGHT: &str = "M9 5l7 7-7 7";
    pub const LEFT: &str = "M15 5l-7 7 7 7";
    pub const COPY: &str = "M9 9h11v11H9zM5 15H4V4h11v1";
    /// A blade with its guard.
    pub const WEAPONS: &str = "M20 3.500c-6 1-11 5.500-13 10.500l3 3C15 15 19.500 10 20.500 4zM5.500 12.500l6 6M7.500 16.500L3.500 20.500";
    pub const SPARK: &str = "M12 3l2 7 7 2-7 2-2 7-2-7-7-2 7-2z";
    pub const SUN: &str = "M12 8a4 4 0 1 0 .01 0M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.4 1.4M17.6 17.6L19 19M5 19l1.4-1.4M17.6 6.4L19 5";
    pub const MOON: &str = "M20 14.5A8.500 8.500 0 1 1 9.500 4a7 7 0 0 0 10.500 10.500z";
    pub const RAIN: &str = "M7 14a4 4 0 0 1 .5-8A5.5 5.5 0 0 1 18 7.5 3.3 3.3 0 0 1 17.5 14M8 17l-1 3M12.5 17l-1 3M17 17l-1 3";
    pub const WIND: &str = "M3 9h11a3 3 0 1 0-3-3M3 13h15a3 3 0 1 1-3 3M3 17h7";
    pub const FOG: &str = "M4 8h16M6 12h14M4 16h12M9 20h9";
    pub const SPEED: &str = "M4 18a9 9 0 1 1 16 0M12 14l4.5-5";
    pub const SMILE: &str = "M12 4a8 8 0 1 0 .01 0M8.5 13.5c.8 1.5 2 2.2 3.5 2.2s2.7-.7 3.5-2.2M9 9.5v.5M15 9.5v.5";
    pub const STAR: &str = "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1.1 5.900-5.300-2.900-5.300 2.900 1.100-5.900-4.300-4.100 5.900-.8z";
    pub const FOLDER: &str = "M3 6h6l2 2.5h10V19H3z";
    pub const GEAR: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 .01 0M9 15a2 2 0 1 0 .01 0";
    pub const DOWNLOAD: &str = "M12 4v11M7.500 10.500L12 15l4.500-4.500M5 20h14";
    pub const PLUG: &str = "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4";
    pub const MINIMISE: &str = "M6 12h12";
    pub const MAXIMISE: &str = "M6.500 6.500h11v11h-11z";
    pub const EYE: &str = "M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9a3 3 0 1 0 .01 0";
    pub const TRASH: &str = "M4 7h16M9 7V4h6v3M6.500 7l1 13h9l1-13";
    pub const WRENCH: &str = "M20 7.500a5 5 0 0 1-6.500 5L7 19a2.100 2.100 0 0 1-3-3l6.500-6.500a5 5 0 0 1 5-6.500l-2.500 3 .5 2.500 2.500.5z";
}

/// The two parts of the R in our logo, in a field that starts at -9, 2 and is 120 by 96.
pub const MARK_BODY: &str = "M16.5,7.1h48c13.04,-0.18 24.48,8.66 27.59,21.33c0.77,3.15 0.98,6.33 0.67,9.42l-26.46,5.29c2.5,-1.35 4.2,-4 4.2,-7.04c0,-4.42 -3.58,-8 -8,-8h-20v16h19l-45,9zM68.5,61.9l17,31h-30l-15,-28h-7v28h-26l0,-30.8l74.43,-14.89c-2.46,6.21 -7.12,11.51 -13.43,14.69z";
pub const MARK_CUT: &str = "M-7 60.4375L87 40.85L109 38.20L87 44.35L-7 62.36Z";

/// The same for small sizes, where the cut needs to be wider.
pub const SMALL_BODY: &str = "M16,7.2h48c13.04,-0.18 24.48,8.66 27.59,21.33c0.69,2.81 0.93,5.64 0.76,8.4l-24.7,4.94c1.46,-1.45 2.36,-3.45 2.36,-5.67c0,-4.42 -3.58,-8 -8,-8h-20v16h14l-40,8zM69,61.8l17,31h-30l-15,-28h-7v28h-26l0,-29.8l73.97,-14.79c-2.56,5.73 -7.04,10.6 -12.97,13.59z";
pub const SMALL_CUT: &str = "M0 58.405L80 41.10L102 39.60L80 46.90L0 61.59Z";

thread_local! {
    static DRAWN: RefCell<HashMap<(String, u32), TextureHandle>> = RefCell::default();
    static PICTURES: RefCell<HashMap<String, TextureHandle>> = RefCell::default();
}

/// Forget everything that was drawn, because the window and its graphics card are gone.
pub fn forget() {
    DRAWN.with_borrow_mut(HashMap::clear);
    PICTURES.with_borrow_mut(HashMap::clear);
}

/// An SVG file as a picture that is exactly as wide as it is shown.
fn svg(ctx: &egui::Context, key: String, text: impl FnOnce() -> String, width: f32) -> TextureHandle {
    let pixels = (width * ctx.pixels_per_point()).round().clamp(1.0, 2048.0) as u32;
    DRAWN.with_borrow_mut(|all| {
        // While a window is being resized, every size would leave its own pictures behind.
        if all.len() > 400 {
            all.clear();
        }
        all.entry((key.clone(), pixels))
            .or_insert_with(|| {
                let tree = usvg::Tree::from_str(&text(), &usvg::Options::default(), &usvg::Resolvers::default()).expect("our own drawings are fine");
                let scale = pixels as f32 / tree.size().width();
                let height = (tree.size().height() * scale).ceil().max(1.0) as u32;
                let mut map = tiny_skia::Pixmap::new(pixels, height).expect("a size above 0");
                resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
                let image = egui::ColorImage::from_rgba_premultiplied([pixels as usize, height as usize], map.data());
                ctx.load_texture(key, image, egui::TextureOptions::LINEAR)
            })
            .clone()
    })
}

const ALL: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };

/// `width` is that of the line, in the units of the drawing.
pub fn icon(p: &Painter, path: &str, at: Pos2, size: f32, width: f32, color: Color32) {
    let t = svg(
        p.ctx(),
        format!("{width}{path}"),
        || format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="#fff" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/></svg>"##),
        size,
    );
    p.image(t.id(), sharp(p, Rect::from_center_size(at, Vec2::splat(size))), ALL, color);
}

/// On whole pixels, so that a drawing made for its size stays crisp.
fn sharp(p: &Painter, r: Rect) -> Rect {
    let s = p.ctx().pixels_per_point();
    Rect::from_min_size((r.min * s).round() / s, (r.size() * s).round() / s)
}

/// The R. `height` is that of the letter, and the cut always shines in orange.
pub fn mark(p: &Painter, at: Pos2, width: f32, color: Color32) {
    let small = width * p.ctx().pixels_per_point() < 80.0;
    let (body, cut) = if small { (SMALL_BODY, SMALL_CUT) } else { (MARK_BODY, MARK_CUT) };
    for (path, color) in [(body, color), (cut, ORANGE)] {
        mark_part(p, path, at, width, color, 0.0);
    }
}

/// One part of the R. Only what lies below `from` (0 is the top and 1 the bottom) is drawn.
pub fn mark_part(p: &Painter, path: &str, at: Pos2, width: f32, color: Color32, from: f32) {
    let t = svg(p.ctx(), format!("mark{path}"), || format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-9 2 120 96"><path d="{path}" fill="#fff"/></svg>"##), width);
    let r = mark_rect(p, at, width);
    let top = r.top() + r.height() * from;
    p.image(t.id(), Rect::from_min_max(pos2(r.left(), top), r.max), Rect::from_min_max(pos2(0.0, from), pos2(1.0, 1.0)), color);
}

pub fn mark_rect(p: &Painter, at: Pos2, width: f32) -> Rect {
    sharp(p, Rect::from_center_size(at, vec2(width, width * 0.8)))
}

/// The whole name, with its left middle at `at`. Gives back how wide it is.
pub fn logo(p: &Painter, at: Pos2, height: f32, dark: bool) -> f32 {
    let width = height * 7.5;
    let (key, text) = if dark { ("logo dark", include_str!("../art/logo-on-dark.svg")) } else { ("logo light", include_str!("../art/logo-on-light.svg")) };
    let small = height * p.ctx().pixels_per_point() < 50.0;
    let t = svg(p.ctx(), key.into(), || if small { text.replace(MARK_BODY, SMALL_BODY).replace(MARK_CUT, SMALL_CUT) } else { text.into() }, width);
    p.image(t.id(), sharp(p, Rect::from_min_size(at - vec2(0.0, height * 0.5), vec2(width, height))), ALL, Color32::WHITE);
    width
}

/// The whole name in a shape that may move and grow. It is drawn once, as wide as `most`.
pub fn logo_in(p: &Painter, r: Rect, most: f32, dark: bool, seen: f32) {
    let (key, text) = if dark { ("logo dark", include_str!("../art/logo-on-dark.svg")) } else { ("logo light", include_str!("../art/logo-on-light.svg")) };
    let t = svg(p.ctx(), key.into(), || text.into(), most);
    p.image(t.id(), r, ALL, Color32::WHITE.gamma_multiply(seen));
}

/// Words on a few lines at most. What doesn't fit ends in dots.
#[allow(clippy::too_many_arguments)]
pub fn clipped(p: &Painter, at: Pos2, text: &str, size: f32, weight: f32, color: Color32, wrap: f32, rows: usize) {
    let mut j = job(text, size, weight, color, wrap);
    j.wrap.max_rows = rows;
    p.galley(at, p.layout_job(j), color);
}

/// Fill a shape with a picture, cut to fit.
pub fn picture(p: &Painter, t: (egui::TextureId, Vec2), r: Rect, corner: f32, tint: Color32) {
    picture_round(p, t, r, round(corner), tint);
}

/// The same with each corner by itself.
pub fn picture_round(p: &Painter, t: (egui::TextureId, Vec2), r: Rect, corner: CornerRadius, tint: Color32) {
    let (want, have) = (r.width() / r.height(), t.1.x / t.1.y);
    let cut = if have > want { vec2(want / have, 1.0) } else { vec2(1.0, have / want) };
    // In a wide shape a little more of the upper part, where faces are.
    let uv = Rect::from_center_size(pos2(0.5, if cut.y < 0.8 { cut.y * 0.5 + (1.0 - cut.y) * 0.2 } else { 0.5 }), cut);
    p.add(RectShape::filled(r, corner, tint).with_texture(t.0, uv));
}

pub fn round(corner: f32) -> CornerRadius {
    CornerRadius::same(corner.round().clamp(0.0, 255.0) as u8)
}

/// One of the pictures inside this program, by the name of its theme or game.
pub fn theme_picture(ctx: &egui::Context, name: &str) -> Option<(egui::TextureId, Vec2)> {
    theme_texture(ctx, name).map(|t| (t.id(), t.resolution_vec2()))
}
pub fn theme_texture(ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
    let jpg = crate::themes::jpg(name)?;
    PICTURES.with_borrow_mut(|all| {
        if !all.contains_key(name) {
            let i = image::load_from_memory(jpg).ok()?.to_rgb8();
            let i = egui::ColorImage::from_rgb([i.width() as usize, i.height() as usize], &i);
            let options = egui::TextureOptions { mipmap_mode: None, ..egui::TextureOptions::LINEAR };
            all.insert(name.into(), ctx.load_texture(name, i, options));
        }
        all.get(name).cloned()
    })
}

/// The same, small, for grids with many of them. While the others are still being read there is none: that takes a few
/// milliseconds each, so only a few are read in a frame.
pub fn small_picture(ctx: &egui::Context, name: &str) -> Option<(egui::TextureId, Vec2)> {
    let key = format!("small {name}");
    if let Some(t) = PICTURES.with_borrow(|all| all.get(key.as_str()).cloned()) {
        return Some((t.id(), t.resolution_vec2()));
    }
    let jpg = crate::themes::jpg(name)?;
    let (id, frame) = (egui::Id::unique("small pictures"), ctx.cumulative_frame_nr());
    let (last, count): (u64, u32) = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let count = if last == frame { count } else { 0 };
    if count >= 3 {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.insert_temp(id, (frame, count + 1)));
    let i = image::load_from_memory(jpg).ok()?;
    let i = image::imageops::thumbnail(&i.to_rgb8(), 576, (576 * i.height() / i.width()).max(1));
    let t = rgb_texture(ctx, &key, &i);
    let found = (t.id(), t.resolution_vec2());
    PICTURES.with_borrow_mut(|all| all.insert(key, t));
    Some(found)
}

pub fn rgb_texture(ctx: &egui::Context, name: &str, i: &image::RgbImage) -> TextureHandle {
    let i = egui::ColorImage::from_rgb([i.width() as usize, i.height() as usize], i);
    ctx.load_texture(name, i, egui::TextureOptions::LINEAR)
}

/// One of the ready characters, filling a shape.
pub fn cast(p: &Painter, i: usize, r: Rect, corner: f32, tint: Color32) {
    let t = PICTURES.with_borrow_mut(|all| {
        if !all.contains_key("cast") {
            // In rows, because not every graphics card takes pictures as wide as all of them together.
            let long = image::load_from_memory(crate::themes::CAST).ok()?.to_rgb8();
            let side = long.height();
            let mut i = image::RgbImage::new(side * CAST_ACROSS, side * crate::themes::IN_CAST.div_ceil(CAST_ACROSS as usize) as u32);
            for n in 0..crate::themes::IN_CAST as u32 {
                let one = image::imageops::crop_imm(&long, n * side, 0, side, side).to_image();
                image::imageops::replace(&mut i, &one, (n % CAST_ACROSS * side) as i64, (n / CAST_ACROSS * side) as i64);
            }
            all.insert("cast".into(), rgb_texture(p.ctx(), "cast", &i));
        }
        all.get("cast").cloned()
    });
    let Some(t) = t else { return };
    let step = vec2(1.0 / CAST_ACROSS as f32, 1.0 / crate::themes::IN_CAST.div_ceil(CAST_ACROSS as usize) as f32);
    let corner_at = vec2((i % CAST_ACROSS as usize) as f32, (i / CAST_ACROSS as usize) as f32) * step;
    // The middle of a square, as far as the shape needs it.
    let part = if r.width() > r.height() { vec2(1.0, r.height() / r.width()) } else { vec2(r.width() / r.height(), 1.0) };
    let uv = Rect::from_center_size(corner_at.to_pos2() + vec2(0.5, part.y * 0.5) * step, part * 0.99 * step);
    p.add(RectShape::filled(r, round(corner), tint).with_texture(t.id(), uv));
}

const CAST_ACROSS: u32 = 7;

/// Darkness that grows from the middle of a picture to its lower edge, so that words on it can be read.
pub fn shade(p: &Painter, r: Rect, corner: f32, strength: f32) {
    let t = PICTURES.with_borrow_mut(|all| {
        let make = || {
            let rows = (0..64).map(|i| ((i as f32 / 63.0 - 0.3) / 0.7).max(0.0)).map(|t| Color32::from_black_alpha((t * 205.0) as u8));
            p.ctx().load_texture("shade", egui::ColorImage::new([1, 64], rows.collect()), egui::TextureOptions::LINEAR)
        };
        all.entry("shade".into()).or_insert_with(make).clone()
    });
    p.add(RectShape::filled(r, round(corner), Color32::WHITE.gamma_multiply(strength)).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.01), pos2(1.0, 0.99))));
}

/// Starts gently, goes fast and comes to rest softly, for large things that move. From 0 to 1.
pub fn glide(t: f32) -> f32 {
    // The curve of CSS with the points (.62, .02) and (.16, 1).
    let curve = |a: f32, b: f32, s: f32| ((1.0 + 3.0 * a - 3.0 * b) * s + 3.0 * b - 6.0 * a) * s * s + 3.0 * a * s;
    let t = t.clamp(0.0, 1.0);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..14 {
        let s = (low + high) * 0.5;
        if curve(0.62, 0.16, s) < t { low = s } else { high = s }
    }
    if t >= 1.0 { 1.0 } else { curve(0.02, 1.0, (low + high) * 0.5) }
}

pub fn dress(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert("onest".into(), Arc::new(egui::FontData::from_static(include_bytes!("../art/Onest.ttf"))));
    fonts.families.insert(FontFamily::Proportional, vec!["onest".into()]);
    // For scripts, where letters stand below each other.
    fonts.font_data.insert("mono".into(), Arc::new(egui::FontData::from_static(include_bytes!("../art/JetBrainsMono.ttf"))));
    fonts.families.insert(FontFamily::Monospace, vec!["mono".into(), "onest".into()]);
    ctx.set_fonts(fonts);
    // A press is still a press on a PC that is busy or slow.
    ctx.options_mut(|o| o.input_options.max_click_duration = 1.6);
}

/// The parts of the interface that egui draws by itself: the text cursor, marked text and scroll bars.
pub fn recolour(ctx: &egui::Context, c: &Palette) {
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.dark_mode = c.dark;
        v.override_text_color = Some(c.ink);
        // The notes beside the mouse.
        v.window_fill = c.panel;
        v.window_stroke = Stroke::new(1.0, c.dots.gamma_multiply(0.35));
        v.menu_corner_radius = 12.into();
        v.selection.bg_fill = if c.dark { Color32::from_rgb(0x7a, 0x2c, 0x10) } else { Color32::from_rgb(0xff, 0xcf, 0xbd) };
        v.selection.stroke = Stroke::new(1.0, c.ink);
        v.text_cursor.stroke = Stroke::new(2.0, ORANGE);
        v.extreme_bg_color = Color32::TRANSPARENT;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_fill = c.dots;
            w.fg_stroke.color = c.dots;
        }
        s.interaction.selectable_labels = false;
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 6.0, ..egui::style::ScrollStyle::floating() };
    });
}

/// `weight` goes from 400 for plain text to 700.
pub fn job(text: &str, size: f32, weight: f32, color: Color32, wrap: f32) -> LayoutJob {
    let format = egui::TextFormat { font_id: FontId::proportional(size), color, line_height: Some((size * 1.32).round()), coords: VariationCoords::new([(b"wght", weight)]), ..Default::default() };
    let mut j = LayoutJob::single_section(text.into(), format);
    j.wrap.max_width = wrap;
    j
}

pub fn galley(p: &Painter, text: &str, size: f32, weight: f32, color: Color32, wrap: f32) -> Arc<Galley> {
    p.layout_job(job(text, size, weight, color, wrap))
}

/// One line, or as many as are in the text.
pub fn text(p: &Painter, at: Pos2, align: Align2, text: &str, size: f32, weight: f32, color: Color32) -> Rect {
    let g = galley(p, text, size, weight, color, f32::INFINITY);
    let r = align.anchor_size(at, g.size());
    p.galley(r.min, g, color);
    r
}

/// Lines that break at `wrap`. With a centred `align` every line is centred around `at`.
pub fn lines(p: &Painter, at: Pos2, align: Align2, text: &str, size: f32, weight: f32, color: Color32, wrap: f32) -> Rect {
    let mut j = job(text, size, weight, color, wrap);
    j.halign = align.x();
    let g = p.layout_job(j);
    let r = align.anchor_size(at, g.size());
    let x = match align.x() {
        Align::Min => r.left(),
        Align::Center => at.x,
        Align::Max => at.x,
    };
    p.galley(pos2(x, r.top()), g, color);
    r
}

/// One line that ends in … if there is no room for it.
pub fn short(p: &Painter, at: Pos2, text: &str, size: f32, weight: f32, color: Color32, width: f32) -> Rect {
    let mut j = job(text, size, weight, color, width);
    j.wrap.max_rows = 1;
    j.wrap.break_anywhere = true;
    let g = p.layout_job(j);
    let r = Align2::LEFT_CENTER.anchor_size(at, g.size());
    p.galley(r.min, g, color);
    r
}

pub fn shadow(p: &Painter, c: &Palette, r: Rect, corner: f32, down: i8, blur: u8, strength: f32) {
    let color = Color32::from_rgba_unmultiplied(20, 10, 6, (255.0 * (strength * c.shade).min(0.75)) as u8);
    let color = if c.dark { Color32::from_black_alpha(color.a()) } else { color };
    p.add(egui::Shadow { offset: [0, down], blur, spread: 0, color }.as_shape(r, round(corner)));
}

pub fn panel(p: &Painter, c: &Palette, r: Rect, corner: f32) {
    shadow(p, c, r, corner, 30, 80, 0.13);
    p.rect_filled(r, round(corner), c.panel);
}

/// A soft light around a point.
pub fn glow(p: &Painter, at: Pos2, radius: f32, color: Color32, strength: f32) {
    // Rings of a mesh, so it needs no picture and never shows steps at its edge.
    const RINGS: usize = 14;
    const AROUND: usize = 56;
    let mut m = egui::Mesh::default();
    m.colored_vertex(at, color.gamma_multiply(strength));
    for r in 1..=RINGS {
        let t = r as f32 / RINGS as f32;
        let fade = (1.0 - t) * (1.0 - t) * (1.0 + 0.9 * t);
        for a in 0..AROUND {
            let dir = Vec2::angled(a as f32 / AROUND as f32 * std::f32::consts::TAU);
            m.colored_vertex(at + dir * radius * t, color.gamma_multiply(strength * fade));
        }
    }
    let at = |r: usize, a: usize| if r == 0 { 0 } else { (1 + (r - 1) * AROUND + a % AROUND) as u32 };
    for r in 0..RINGS {
        for a in 0..AROUND {
            m.add_triangle(at(r, a), at(r + 1, a), at(r + 1, a + 1));
            if r > 0 {
                m.add_triangle(at(r, a), at(r + 1, a + 1), at(r, a + 1));
            }
        }
    }
    p.add(m);
}

/// The ground of a window, with the orange light at its right side.
pub fn ground(p: &Painter, c: &Palette, r: Rect, glow_at: Pos2, radius: f32) {
    let mut m = egui::Mesh::default();
    let mid = c.ground[0].lerp_to_gamma(c.ground[1], 0.5);
    for (at, color) in [(r.left_top(), c.ground[0]), (r.right_top(), mid), (r.right_bottom(), c.ground[1]), (r.left_bottom(), mid)] {
        m.colored_vertex(at, color);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
    glow(p, glow_at, radius, Color32::from_rgb(0xff, 0x55, 0x22), c.glow);
}

/// Something that can be pressed, with the mouse or with the keyboard.
pub fn tap(ui: &Ui, name: &str, r: Rect) -> Response {
    let a = ui.interact(r, ui.scope_id().with(name), Sense::click());
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if a.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    a
}

/// A line around what the keyboard would press.
pub fn focus(p: &Painter, a: &Response, r: Rect, corner: f32) {
    if a.has_focus() {
        p.rect_stroke(r.expand(3.0), round(corner + 3.0), Stroke::new(2.0, ORANGE), StrokeKind::Outside);
    }
}

/// How far a button is lit by the mouse, from 0 to 1.
pub fn lit(ui: &Ui, a: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(a.id.with("lit"), a.hovered() && ui.is_enabled(), 0.12)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub fn hover(c: &Palette, base: Color32, t: f32) -> Color32 {
    mix(base, if c.dark { Color32::WHITE } else { Color32::BLACK }, t * if c.dark { 0.09 } else { 0.055 })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Main,
    Plain,
    /// Orange in both themes.
    Hot,
}

/// A button with round ends, `height` high and as wide as its words. `right` puts its right end at `at`.
pub fn pill(ui: &Ui, c: &Palette, at: Pos2, right: bool, height: f32, kind: Kind, icon_path: Option<&str>, words: &str) -> (Response, Rect) {
    let p = ui.painter();
    let size = if height >= 48.0 { 16.0 } else { 15.0 };
    let (fill, ink, icon_ink) = match kind {
        Kind::Main => (c.main, c.on_main, c.main_icon),
        Kind::Plain => (c.fill, c.ink, c.ink),
        Kind::Hot => (ORANGE, EMBER, EMBER),
    };
    let g = galley(p, words, size, 500.0, ink, f32::INFINITY);
    let side = height * 0.44;
    let icon_size = height * 0.35;
    let icon_room = if icon_path.is_some() { icon_size + 10.0 } else { 0.0 };
    let width = side * 2.0 + icon_room + g.size().x;
    let r = Rect::from_min_size(if right { at - vec2(width, 0.0) } else { at }, vec2(width, height));
    let a = tap(ui, words, r);
    let t = lit(ui, &a);
    let fill = match kind {
        Kind::Plain => hover(c, fill, t),
        _ => mix(fill, Color32::WHITE, t * 0.13),
    };
    p.rect_filled(r, round(height * 0.5), fill);
    if let Some(path) = icon_path {
        icon(p, path, pos2(r.left() + side + icon_size * 0.5, r.center().y), icon_size, 1.9, icon_ink);
    }
    p.galley(pos2(r.left() + side + icon_room, r.center().y - g.size().y * 0.5), g, ink);
    focus(p, &a, r, height * 0.5);
    (a, r)
}

/// A round button with one icon.
pub fn round_button(ui: &Ui, c: &Palette, name: &str, at: Pos2, size: f32, path: &str, fill: Option<Color32>) -> Response {
    let r = Rect::from_center_size(at, Vec2::splat(size));
    let a = tap(ui, name, r).on_hover_cursor(CursorIcon::PointingHand);
    let (p, t) = (ui.painter(), lit(ui, &a));
    match fill {
        Some(f) => {
            shadow(p, c, r, size * 0.5, 4, 14, 0.12);
            p.circle_filled(at, size * 0.5, hover(c, f, t));
        }
        None => {
            p.circle_filled(at, size * 0.5, c.ink.gamma_multiply(t * 0.09));
        }
    }
    icon(p, path, at, size * 0.45, 2.0, c.ink);
    focus(p, &a, r, size * 0.5);
    a
}

/// A black tile with an icon in it.
pub fn tile(p: &Painter, c: &Palette, r: Rect, path: &str, ink: Color32) {
    p.rect_filled(r, round(r.height() * 0.3), c.tile);
    icon(p, path, r.center(), r.height() * 0.44, 1.7, ink);
}

pub fn dashes(p: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    p.extend(Shape::dashed_line(&[from, to], stroke, 6.0, 6.0));
}

/// A circle of dashes.
pub fn dashed_ring(p: &Painter, at: Pos2, radius: f32, stroke: Stroke) {
    let count = (radius * std::f32::consts::TAU / 9.0).round();
    let step = std::f32::consts::TAU / count;
    for i in 0..count as usize {
        let a = i as f32 * step;
        p.line_segment([at + Vec2::angled(a) * radius, at + Vec2::angled(a + step * 0.55) * radius], stroke);
    }
}

/// Part of a circle, from the top to the right. `part` is 0 to 1.
pub fn arc(p: &Painter, at: Pos2, radius: f32, from: f32, part: f32, stroke: Stroke) {
    let n = (64.0 * part).ceil().max(2.0) as usize;
    let points: Vec<Pos2> = (0..=n).map(|i| at + Vec2::angled((from + part * i as f32 / n as f32 - 0.25) * std::f32::consts::TAU) * radius).collect();
    let ends = [points[0], points[n]];
    p.add(Shape::line(points, stroke));
    for e in ends {
        p.circle_filled(e, stroke.width * 0.5, stroke.color);
    }
}

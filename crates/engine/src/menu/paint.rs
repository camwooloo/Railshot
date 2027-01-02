//! Draws screens. Every shape is one polygon with soft edges of its own, so that colours can change across it, pictures
//! fit into it, and shadows and glows follow its outline.

use super::theme::Skin;
use super::values::{Known, number, plain};
use super::{
    Align, Element, Enter, Fit, Kind, Moves, Paint, Role, Screen, Shape, Style, badge, layout,
};
use egui::epaint::text::VariationCoords;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::text::LayoutJob;
use egui::{
    Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Stroke, TextureHandle, TextureId,
    Vec2, pos2, vec2,
};
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The fonts of the engine: a name, the words for people and the file. All are free to use in any game.
pub const FONTS: &[(&str, &str, &[u8])] = &[
    ("onest", "Onest, clear", &[]),
    (
        "marcellus",
        "Marcellus, classical",
        include_bytes!("fonts/marcellus.ttf"),
    ),
    (
        "cinzel",
        "Cinzel, carved",
        include_bytes!("fonts/cinzel.ttf"),
    ),
    (
        "rajdhani",
        "Rajdhani, technical",
        include_bytes!("fonts/rajdhani.ttf"),
    ),
    (
        "orbitron",
        "Orbitron, space",
        include_bytes!("fonts/orbitron.ttf"),
    ),
    (
        "fredoka",
        "Fredoka, round",
        include_bytes!("fonts/fredoka.ttf"),
    ),
    (
        "bangers",
        "Bangers, comic",
        include_bytes!("fonts/bangers.ttf"),
    ),
    (
        "patrickhand",
        "Patrick Hand, written",
        include_bytes!("fonts/patrickhand.ttf"),
    ),
    (
        "pressstart2p",
        "Press Start, pixels",
        include_bytes!("fonts/pressstart2p.ttf"),
    ),
];

/// Give an interface the fonts of the engine. They are there from its next picture on.
pub fn dress(ctx: &egui::Context) {
    for (name, _, bytes) in FONTS.iter().filter(|f| !f.2.is_empty()) {
        add_font(ctx, name, egui::FontData::from_static(bytes));
    }
}

fn add_font(ctx: &egui::Context, name: &str, data: egui::FontData) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    ctx.add_font(FontInsert::new(
        name,
        data,
        vec![InsertFontFamily {
            family: FontFamily::Name(name.into()),
            priority: FontPriority::Highest,
        }],
    ));
}

/// Every interface has its own pictures, because they live with its graphics card.
#[derive(Default)]
struct Kept {
    icons: HashMap<(&'static str, u32), TextureHandle>,
    /// Nothing for a file that can't be read, so that it isn't tried in every picture.
    pictures: HashMap<String, Option<TextureHandle>>,
    fonts: HashSet<String>,
}

fn kept(ctx: &egui::Context) -> Arc<Mutex<Kept>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<Kept>>>(egui::Id::unique("menu pictures"))
            .clone()
    })
}

fn family(ctx: &egui::Context, root: &Path, name: &str) -> FontFamily {
    if name == "onest" {
        return FontFamily::Proportional;
    }
    let f = FontFamily::Name(name.into());
    if ctx.fonts(|x| x.definitions().families.contains_key(&f)) {
        return f;
    }
    // One of the project's own. It is there from the next picture on.
    let new = kept(ctx).lock().unwrap().fonts.insert(name.into());
    if new && crate::assets::plain_name(name).is_ok() {
        let file = ["ttf", "otf"]
            .into_iter()
            .find_map(|e| std::fs::read(root.join("fonts").join(format!("{name}.{e}"))).ok());
        // A broken file would stop the program inside of egui.
        if let Some(bytes) = file.filter(|b| readable(b)) {
            add_font(ctx, name, egui::FontData::from_owned(bytes));
            ctx.request_repaint();
        }
    }
    FontFamily::Proportional
}
/// Whether a font file is whole: every table lies inside of it, and those that are needed are there.
fn readable(b: &[u8]) -> bool {
    let number = |at: usize, len: usize| {
        b.get(at..at + len)
            .map(|x| x.iter().fold(0usize, |a, v| a << 8 | *v as usize))
    };
    if !matches!(number(0, 4), Some(0x0001_0000 | 0x4F54_544F | 0x7472_7565)) {
        return false;
    }
    let tables = number(4, 2).unwrap_or(0);
    let whole =
        |i: usize| Some(number(12 + i * 16 + 8, 4)? + number(12 + i * 16 + 12, 4)? <= b.len());
    let has = |name: &[u8]| (0..tables).any(|i| b.get(12 + i * 16..16 + i * 16) == Some(name));
    (0..tables).all(|i| whole(i) == Some(true))
        && [b"cmap", b"head", b"hhea", b"maxp", b"hmtx"]
            .iter()
            .all(|n| has(*n))
}

/// Icons in a field of 24 by 24. True for those that are filled, and false for those made of lines.
pub const ICONS_ALL: &[(&str, bool, &str)] = &[
    (
        "heart",
        true,
        "M12 20.500C5 15.500 2.500 12 2.500 8.400A4.900 4.900 0 0 1 12 6.700a4.900 4.900 0 0 1 9.500 1.700c0 3.600-2.500 7.100-9.500 12.100z",
    ),
    (
        "star",
        true,
        "M12 2.500l2.900 6.100 6.600.9-4.800 4.600 1.200 6.700L12 17.600l-5.900 3.200 1.200-6.700L2.500 9.500l6.600-.9z",
    ),
    (
        "coin",
        true,
        "M12 2.500a9.500 9.500 0 1 0 .01 0zM12 5a7 7 0 1 1-.01 0zM12 7l3.200 5-3.200 5-3.200-5z",
    ),
    (
        "gem",
        true,
        "M7 4h10l4.500 5.500L12 20.500 2.500 9.500zM8 9.500l4 7.500 4-7.500z",
    ),
    (
        "key",
        true,
        "M8 7a5 5 0 1 0 4.700 6.700H15V17h3.500v-3.300H21V10.300h-8.300A5 5 0 0 0 8 7zm0 3.200a1.800 1.800 0 1 1-.01 0z",
    ),
    (
        "bolt",
        true,
        "M13.500 2L4.500 13.500H11L9.500 22l9.500-12h-6.500z",
    ),
    (
        "drop",
        true,
        "M12 2.500c4 5 6.500 8.200 6.500 11.700a6.500 6.500 0 0 1-13 0C5.500 10.700 8 7.500 12 2.500z",
    ),
    (
        "flame",
        true,
        "M12.500 2c1 4 5.800 6 5.800 11.500a6.300 6.300 0 0 1-12.600 0c0-2.500 1.300-4 2.600-5.500.3 1.500.9 2.300 1.900 2.800C10 7.500 10.500 4.500 12.500 2z",
    ),
    (
        "leaf",
        true,
        "M20.500 3.500c.8 8.500-2.500 14-9 14-1.500 0-2.800-.4-3.900-1.100L5 21l-1.700-.9 3-5C3.500 9.500 9.500 4 20.500 3.500z",
    ),
    (
        "snow",
        false,
        "M12 3v18M4.200 7.500l15.600 9M19.800 7.500l-15.600 9M9.500 4.500L12 7l2.500-2.500M9.500 19.500L12 17l2.500 2.500",
    ),
    (
        "shield",
        true,
        "M12 2.500l8 2.700v6.300c0 4.800-3.200 8.400-8 10-4.800-1.600-8-5.200-8-10V5.200z",
    ),
    (
        "potion",
        true,
        "M9 2.500h6v2h-1v4.200l4.800 7.800a3.300 3.300 0 0 1-2.800 5H8a3.300 3.300 0 0 1-2.800-5L10 8.700V4.500H9z",
    ),
    (
        "bag",
        true,
        "M8.500 7V5.500a3.500 3.500 0 0 1 7 0V7H19l1.200 13.500H3.800L5 7zM10.500 7h3V5.500a1.500 1.500 0 0 0-3 0z",
    ),
    (
        "apple",
        true,
        "M12.700 6.500C13 4 14.500 2.500 17 2.200c.2 2.300-1.300 4-3.300 4.400 4.500-.9 6.800 1.700 6.800 5.400 0 4.500-3 9.500-5.800 9.500-1.200 0-1.700-.6-2.700-.6s-1.500.6-2.700.6C6.500 21.500 3.500 16.500 3.500 12c0-3.800 2.700-6.400 6.200-5.600 1 .2 1.800.6 3 .1z",
    ),
    (
        "gift",
        true,
        "M3.500 8H8a3 3 0 1 1 4-3.500A3 3 0 1 1 16 8h4.500v4H13V8h-2v4H3.500zM4.500 13.500H11v7.500H4.500zM13 13.500h6.500v7.500H13z",
    ),
    (
        "trophy",
        true,
        "M7 3h10v2h3.500c0 4.500-1.500 7-4.300 7.300A5 5 0 0 1 13 14.800V18h3v2.500H8V18h3v-3.200a5 5 0 0 1-3.200-2.500C5 12 3.500 9.500 3.500 5H7z",
    ),
    ("crown", true, "M3 7l5 4.500L12 4l4 7.500L21 7l-2 12H5z"),
    ("flag", true, "M5 2.500h2V4h12l-3 4.500L19 13H7v8.500H5z"),
    (
        "map",
        false,
        "M3.500 6L9 4l6 2 5.500-2v14L15 20l-6-2-5.500 2zM9 4v14M15 6v14",
    ),
    (
        "compass",
        false,
        "M12 3a9 9 0 1 0 .01 0M15.500 8.500l-2 5-5 2 2-5z",
    ),
    ("clock", false, "M12 3a9 9 0 1 0 .01 0M12 7v5.500l3.500 2"),
    (
        "hourglass",
        false,
        "M6 3h12M6 21h12M7.500 3c0 5 4.500 5.500 4.500 9s-4.500 4-4.500 9M16.500 3c0 5-4.500 5.500-4.500 9s4.500 4 4.500 9",
    ),
    (
        "sun",
        false,
        "M12 8a4 4 0 1 0 .01 0M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.400 1.400M17.600 17.600L19 19M5 19l1.400-1.400M17.600 6.400L19 5",
    ),
    (
        "moon",
        true,
        "M20.500 14.500A9 9 0 1 1 9.500 3.500a7.300 7.300 0 0 0 11 11z",
    ),
    (
        "eye",
        false,
        "M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9a3 3 0 1 0 .01 0",
    ),
    (
        "target",
        false,
        "M12 4a8 8 0 1 0 .01 0M12 9.500a2.500 2.500 0 1 0 .01 0M12 2v4M12 18v4M2 12h4M18 12h4",
    ),
    (
        "lock",
        false,
        "M6 11h12v9.500H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3M12 14.500v2.500",
    ),
    (
        "gear",
        false,
        "M12 8.800a3.200 3.200 0 1 0 .01 0M10.500 3h3l.5 2.600 1.900.8 2.200-1.500 2.100 2.100-1.500 2.200.8 1.900L22 11.500v2l-2.500.6-.8 1.900 1.500 2.200-2.100 2.100-2.200-1.500-1.900.8L13.500 22h-3l-.5-2.400-1.900-.8-2.200 1.500-2.100-2.100 1.500-2.200-.8-1.900L2 13.500v-2l2.500-.6.8-1.900-1.500-2.200 2.100-2.100 2.200 1.500 1.900-.8z",
    ),
    (
        "sliders",
        false,
        "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 .01 0M9 15a2 2 0 1 0 .01 0",
    ),
    ("play", true, "M6.500 3.500v17l14-8.500z"),
    ("pause", true, "M6 4h4v16H6zM14 4h4v16h-4z"),
    ("check", false, "M4.500 12.500l5 5L19.500 7"),
    ("cross", false, "M6 6l12 12M18 6L6 18"),
    ("plus", false, "M12 5v14M5 12h14"),
    ("minus", false, "M5 12h14"),
    ("left", false, "M15 5l-7 7 7 7"),
    ("right", false, "M9 5l7 7-7 7"),
    ("up", false, "M5 15l7-7 7 7"),
    ("down", false, "M5 9l7 7 7-7"),
    (
        "again",
        false,
        "M4 12a8 8 0 1 1 2.500 5.800M4 12V6.500M4 12h5.500",
    ),
    (
        "home",
        false,
        "M3.500 11.500L12 4l8.500 7.500M6 9.500V20h12V9.500M10 20v-6h4v6",
    ),
    (
        "save",
        false,
        "M5 4h11l4 4v12H4V5a1 1 0 0 1 1-1zM8 4v5h7V4M8 20v-6h8v6",
    ),
    ("folder", false, "M3 6h6l2 2.500h10V19H3z"),
    (
        "sound",
        false,
        "M4 9.500v5h3.500L12 19V5L7.500 9.500zM15.500 9a4.500 4.500 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11",
    ),
    (
        "mute",
        false,
        "M4 9.500v5h3.500L12 19V5L7.500 9.500zM16 9.500l5 5M21 9.500l-5 5",
    ),
    (
        "music",
        false,
        "M9 18V5l11-2v13M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM20 16a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
    ),
    (
        "gamepad",
        false,
        "M7 8h10a5 5 0 0 1 4.500 6.500c-.8 3-3.500 3-5 .5H7.500c-1.500 2.500-4.200 2.500-5-.5A5 5 0 0 1 7 8zM8 10.500v3M6.500 12h3M16 12h.01",
    ),
    (
        "keyboard",
        false,
        "M3 6.500h18v11H3zM6.500 10h.01M10 10h.01M14 10h.01M17.500 10h.01M7.500 14h9",
    ),
    (
        "mouse",
        false,
        "M12 3a5.500 5.500 0 0 1 5.500 5.500v7a5.500 5.500 0 0 1-11 0v-7A5.500 5.500 0 0 1 12 3zM12 6.500v4",
    ),
    ("screen", false, "M3 5h18v11.500H3zM9 20.500h6M12 16.500v4"),
    (
        "person",
        true,
        "M12 3a4.500 4.500 0 1 1-.01 0zM3.500 21c.5-5 4-7.500 8.500-7.500s8 2.500 8.500 7.500z",
    ),
    (
        "people",
        false,
        "M9 5a3.500 3.500 0 1 0 .01 0M2.500 20c.5-4 3-6 6.500-6s6 2 6.500 6M16 5.300a3.500 3.500 0 0 1 0 6.400M18 14.300c2 .8 3.200 2.700 3.500 5.700",
    ),
    ("chat", false, "M4 5h16v11h-9l-5 4v-4H4zM8 9h8M8 12h5"),
    (
        "quest",
        true,
        "M10 2.500h4L13.300 15h-2.600zM12 17a2.300 2.300 0 1 1-.01 0z",
    ),
    (
        "question",
        false,
        "M8 8.500a4 4 0 1 1 5.500 3.700c-1 .5-1.500 1.300-1.500 2.800M12 19h.01",
    ),
    (
        "book",
        false,
        "M12 6c-2-1.500-5-2-8.500-2v14c3.500 0 6.500.5 8.500 2 2-1.500 5-2 8.500-2V4C17 4 14 4.500 12 6zM12 6v14",
    ),
    (
        "camera",
        false,
        "M4 7.500h4L9.500 5h5L16 7.500h4V19H4zM12 9.500a3.500 3.500 0 1 0 .01 0",
    ),
    (
        "cart",
        false,
        "M3 4h2.500l2.500 11h10l2.500-8H6.500M9.500 18.500a1 1 0 1 0 .01 0M16.500 18.500a1 1 0 1 0 .01 0",
    ),
    (
        "bell",
        false,
        "M6 17V11a6 6 0 0 1 12 0v6l1.500 1.500h-15zM10 21h4",
    ),
    (
        "paw",
        true,
        "M12 12c3 0 5.500 2.800 5.500 5.500 0 3-2.800 3-5.500 3s-5.500 0-5.500-3C6.500 14.800 9 12 12 12zM5 8.500a2 2.500 0 1 1-.01 0zM9.300 4a2 2.700 0 1 1-.01 0zM14.700 4a2 2.700 0 1 1-.01 0zM19 8.500a2 2.500 0 1 1-.01 0z",
    ),
    (
        "mushroom",
        true,
        "M12 3c5.500 0 9.500 3.800 9.500 8.500 0 1.300-1 2-2.500 2H5c-1.500 0-2.500-.7-2.500-2C2.500 6.800 6.500 3 12 3zM9 15h6l1 4.500c.2 1-.5 2-1.800 2H9.800c-1.300 0-2-1-1.800-2z",
    ),
    (
        "tree",
        true,
        "M12 2l5.500 7H15l5 7h-6.500v5.500h-3V16H4l5-7H6.500z",
    ),
    (
        "car",
        true,
        "M5.500 10L7.500 5.500h9L18.500 10 21 11.500V18h-2.500v2h-3v-2h-7v2h-3v-2H3v-6.500zM8 10h8l-1.200-2.500H9.200z",
    ),
    (
        "wave",
        false,
        "M3 9c3-3 6-3 9 0s6 3 9 0M3 16c3-3 6-3 9 0s6 3 9 0",
    ),
    (
        "spark",
        true,
        "M12 2l2.200 7.800L22 12l-7.800 2.200L12 22l-2.200-7.800L2 12l7.800-2.200z",
    ),
    ("dot", true, "M12 7a5 5 0 1 1-.01 0z"),
    (
        "brush",
        true,
        "M2 13c3-4 6-2 9-3s7-4 11-2c-2 1-3 2-3 3 1 0 2 0 2.500.5C18 14 14 13 11 15s-6 2-9-2z",
    ),
];

pub fn icon(name: &str) -> Option<&'static (&'static str, bool, &'static str)> {
    ICONS_ALL.iter().find(|i| i.0 == name)
}
pub fn icon_names() -> String {
    ICONS_ALL.iter().map(|i| i.0).collect::<Vec<_>>().join(", ")
}

fn icon_texture(ctx: &egui::Context, name: &str, pixels: f32) -> Option<TextureHandle> {
    let (name, filled, path) = *icon(name)?;
    // A few sizes are enough: the graphics card does the rest.
    let side = ((pixels.clamp(16.0, 512.0).log2() * 2.0).ceil() * 0.5)
        .exp2()
        .ceil() as u32;
    let k = kept(ctx);
    let mut k = k.lock().unwrap();
    let t = k.icons.entry((name, side)).or_insert_with(|| {
        let how = if filled { "fill=\"#fff\" fill-rule=\"evenodd\"" } else { "fill=\"none\" stroke=\"#fff\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"" };
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" {how}/></svg>"#);
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("our own drawings are fine");
        let mut map = tiny_skia::Pixmap::new(side, side).expect("a size above 0");
        resvg::render(&tree, tiny_skia::Transform::from_scale(side as f32 / 24.0, side as f32 / 24.0), &mut map.as_mut());
        ctx.load_texture(name, egui::ColorImage::from_rgba_premultiplied([side as usize; 2], map.data()), egui::TextureOptions::LINEAR)
    });
    Some(t.clone())
}

pub const PICTURE_FILES: &[&str] = &["png", "jpg", "jpeg", "webp", "svg"];

fn picture_texture(ctx: &egui::Context, root: &Path, name: &str) -> Option<TextureHandle> {
    let k = kept(ctx);
    let mut k = k.lock().unwrap();
    if k.pictures.len() > 300 {
        k.pictures.clear();
    }
    k.pictures
        .entry(name.to_string())
        .or_insert_with(|| {
            let name = crate::assets::plain_name(name).ok()?;
            let (kind, bytes) = PICTURE_FILES.iter().find_map(|e| {
                Some((
                    *e,
                    std::fs::read(root.join("pictures").join(format!("{name}.{e}"))).ok()?,
                ))
            })?;
            let image = if kind == "svg" {
                let tree = usvg::Tree::from_data(
                    &bytes,
                    &usvg::Options::default(),
                    &usvg::Resolvers::default(),
                )
                .ok()?;
                let scale = 1024.0 / tree.size().width().max(tree.size().height()).max(1.0);
                let (w, h) = (
                    (tree.size().width() * scale).ceil().max(1.0) as u32,
                    (tree.size().height() * scale).ceil().max(1.0) as u32,
                );
                let mut map = tiny_skia::Pixmap::new(w, h)?;
                resvg::render(
                    &tree,
                    tiny_skia::Transform::from_scale(scale, scale),
                    &mut map.as_mut(),
                );
                egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], map.data())
            } else {
                let i = image::load_from_memory(&bytes).ok()?;
                let i = if i.width().max(i.height()) > 4096 {
                    i.thumbnail(4096, 4096)
                } else {
                    i
                }
                .to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied(
                    [i.width() as usize, i.height() as usize],
                    &i,
                )
            };
            Some(ctx.load_texture(
                name,
                image,
                egui::TextureOptions {
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..egui::TextureOptions::LINEAR
                },
            ))
        })
        .clone()
}

/// The outline of a shape, clockwise from the upper left.
pub fn outline(shape: Shape, r: Rect, corner: f32) -> Vec<Pos2> {
    let half = r.width().min(r.height()) * 0.5;
    let k = corner.clamp(0.0, half.max(0.0));
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    match shape {
        Shape::Round if k < 0.5 => vec![
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ],
        Shape::Round => {
            let n = ((k.sqrt() * 2.2) as usize).clamp(3, 24);
            let mut out = Vec::with_capacity(n * 4 + 4);
            for (c, from) in [
                (pos2(l + k, t + k), 180.0_f32),
                (pos2(rr - k, t + k), 270.0),
                (pos2(rr - k, b - k), 0.0),
                (pos2(l + k, b - k), 90.0),
            ] {
                out.extend((0..=n).map(|i| {
                    c + Vec2::angled((from + 90.0 * i as f32 / n as f32).to_radians()) * k
                }));
            }
            out
        }
        Shape::Cut if k >= 0.5 => vec![
            pos2(l + k, t),
            pos2(rr - k, t),
            pos2(rr, t + k),
            pos2(rr, b - k),
            pos2(rr - k, b),
            pos2(l + k, b),
            pos2(l, b - k),
            pos2(l, t + k),
        ],
        Shape::Slant => {
            let k = corner.clamp(0.0, r.width() * 0.45).min(r.height());
            vec![pos2(l + k, t), pos2(rr, t), pos2(rr - k, b), pos2(l, b)]
        }
        Shape::Arrow => {
            let (k, m) = (corner.max(half * 0.5).min(r.width() * 0.5), r.center().y);
            vec![
                pos2(l, m),
                pos2(l + k, t),
                pos2(rr - k, t),
                pos2(rr, m),
                pos2(rr - k, b),
                pos2(l + k, b),
            ]
        }
        Shape::Brush => {
            // Always the same for one shape, so that it doesn't shiver.
            let noise = |i: u32| ((i.wrapping_mul(0x9E37_79B9) >> 13) % 1000) as f32 / 1000.0;
            let (side, edge) = (
                corner.min(r.width() * 0.2).max(1.0),
                (r.height() * 0.035).min(4.0),
            );
            let (rows, bends) = (6, 9);
            let mut out = vec![];
            out.extend((0..bends).map(|i| {
                pos2(
                    l + side + (r.width() - 2.0 * side) * i as f32 / bends as f32,
                    t + edge * noise(i + 3),
                )
            }));
            out.extend((0..=rows).map(|i| {
                pos2(
                    rr - side * noise(i * 2 + 40),
                    t + edge + (r.height() - 2.0 * edge) * i as f32 / rows as f32,
                )
            }));
            out.extend((0..bends).rev().map(|i| {
                pos2(
                    l + side + (r.width() - 2.0 * side) * i as f32 / bends as f32,
                    b - edge * noise(i + 21),
                )
            }));
            out.extend((0..=rows).rev().map(|i| {
                pos2(
                    l + side * noise(i * 2 + 71),
                    t + edge + (r.height() - 2.0 * edge) * i as f32 / rows as f32,
                )
            }));
            out
        }
        Shape::Oval => {
            let n = ((half.sqrt() * 5.0) as usize).clamp(16, 96);
            (0..n)
                .map(|i| {
                    r.center()
                        + Vec2::angled(std::f32::consts::TAU * i as f32 / n as f32) * r.size() * 0.5
                })
                .collect()
        }
        _ => vec![
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ],
    }
}

/// Which way is out at each corner, as long as it takes to move both edges out by 1.
fn outwards(points: &[Pos2]) -> Vec<Vec2> {
    let n = points.len();
    let edge = |a: Pos2, b: Pos2| {
        let d = (b - a).normalized();
        vec2(d.y, -d.x)
    };
    (0..n)
        .map(|i| {
            let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let (u, v) = (edge(a, p), edge(p, b));
            let m = (u + v) * 0.5;
            if m.length_sq() < 0.05 {
                if u == Vec2::ZERO { v } else { u }
            } else {
                m / m.length_sq().max(0.25)
            }
        })
        .collect()
}

/// A colour that changes evenly across a shape.
#[derive(Clone, Copy)]
struct Fill {
    from: Color32,
    to: Color32,
    /// In degrees. 0 goes from top to bottom.
    turn: f32,
}

impl Fill {
    fn plain(c: Color32) -> Self {
        Self {
            from: c,
            to: c,
            turn: 0.0,
        }
    }
    fn at(&self, p: Pos2, r: Rect) -> Color32 {
        if self.from == self.to {
            return self.from;
        }
        let d = Vec2::angled((90.0 + self.turn).to_radians());
        let long = (r.width() * d.x.abs() + r.height() * d.y.abs()).max(0.001);
        self.from.lerp_to_gamma(
            self.to,
            ((p - r.center()).dot(d) / long + 0.5).clamp(0.0, 1.0),
        )
    }
}

/// Fill an outline, with a soft edge of one pixel. A picture is stretched over `uv`.
fn fill(p: &Painter, points: &[Pos2], r: Rect, fill: Fill, picture: Option<(TextureId, Rect)>) {
    if points.len() < 3 || r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let soft = 0.5 / p.pixels_per_point();
    let out = outwards(points);
    let uv = |at: Pos2| {
        picture.map_or(WHITE_UV, |(_, uv)| {
            uv.lerp_inside(((at - r.min) / r.size()).clamp(Vec2::ZERO, Vec2::splat(1.0)))
        })
    };
    let mut m = Mesh::with_texture(picture.map_or(TextureId::default(), |t| t.0));
    let n = points.len() as u32;
    m.vertices.reserve(points.len() * 2 + 1);
    for (i, at) in points.iter().enumerate() {
        let (a, b) = (*at - out[i] * soft, *at + out[i] * soft);
        m.vertices.push(Vertex {
            pos: a,
            uv: uv(a),
            color: fill.at(a, r),
        });
        m.vertices.push(Vertex {
            pos: b,
            uv: uv(b),
            color: Color32::TRANSPARENT,
        });
    }
    let c = r.center();
    m.vertices.push(Vertex {
        pos: c,
        uv: uv(c),
        color: fill.at(c, r),
    });
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(n * 2, i * 2, j * 2);
        m.add_triangle(i * 2, i * 2 + 1, j * 2 + 1);
        m.add_triangle(i * 2, j * 2 + 1, j * 2);
    }
    p.add(m);
}

/// A shape with edges that fade out over `blur`, for shadows and glows.
fn soft(p: &Painter, points: &[Pos2], r: Rect, blur: f32, color: Color32) {
    if points.len() < 3 || blur <= 0.0 || color.a() == 0 {
        return;
    }
    const STEPS: u32 = 5;
    let out = outwards(points);
    let inner = (blur * 0.5).min(r.width().min(r.height()) * 0.45);
    let mut m = Mesh::default();
    let n = points.len() as u32;
    for s in 0..=STEPS {
        let t = s as f32 / STEPS as f32;
        let away = -inner + (inner + blur) * t;
        let strong = (1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t);
        for (i, at) in points.iter().enumerate() {
            m.colored_vertex(*at + out[i] * away, color.gamma_multiply(strong));
        }
    }
    m.colored_vertex(r.center(), color);
    let c = n * (STEPS + 1);
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(c, i, j);
        for s in 0..STEPS {
            let (a, b) = (s * n, (s + 1) * n);
            m.add_triangle(a + i, b + i, b + j);
            m.add_triangle(a + i, b + j, a + j);
        }
    }
    p.add(m);
}

/// Letters as an element wants them.
struct Letters {
    size: f32,
    weight: f32,
    font: String,
    color: Color32,
    outline: f32,
}

/// What the player does with an element, and what it shows just now.
#[derive(Clone, Default)]
pub struct Now {
    /// How much the mouse or the gamepad is on it, from 0 to 1.
    pub lit: f32,
    /// Chosen with keys or a gamepad, which is shown more clearly.
    pub chosen: bool,
    pub down: bool,
    /// What a bar, slider or switch shows, moving towards its value. `trail` follows behind.
    pub part: f32,
    pub trail: f32,
    /// Being written in, or waiting for a new key.
    pub busy: bool,
    /// For a badge: how long it has been playing. Nothing when it rests.
    pub age: Option<f32>,
}

/// Where and how a screen is drawn.
pub struct Canvas<'a> {
    pub p: Painter,
    pub origin: Pos2,
    pub scale: f32,
    pub skin: Skin,
    pub alpha: f32,
    /// The folder of the project.
    pub root: &'a Path,
    pub time: f64,
    /// Badges are there at once, as in pictures, instead of after a moment.
    pub wait: bool,
}

/// The letters of a theme, in the designer's own lists.
pub fn own_family(name: &str) -> FontFamily {
    if name == "onest" {
        FontFamily::Proportional
    } else {
        FontFamily::Name(name.into())
    }
}

pub fn usual_size(e: &Element) -> f32 {
    e.size.unwrap_or(match e.kind {
        Kind::Key if e.does.is_empty() => 24.0,
        Kind::Bar => 18.0,
        Kind::Slider | Kind::Switch | Kind::Choice | Kind::Key => 27.0,
        _ => 30.0,
    })
}

fn job(
    ctx: &egui::Context,
    root: &Path,
    words: &str,
    l: &Letters,
    wrap: f32,
    align: egui::Align,
) -> LayoutJob {
    let format = egui::TextFormat {
        font_id: FontId::new(l.size, family(ctx, root, &l.font)),
        color: l.color,
        line_height: Some(l.size * 1.28),
        coords: VariationCoords::new([(b"wght", l.weight)]),
        ..Default::default()
    };
    let mut j = LayoutJob::single_section(words.into(), format);
    j.wrap.max_width = wrap;
    j.halign = align;
    j
}

fn letters(skin: &Skin, e: &Element, size: f32, color: Color32) -> Letters {
    let t = skin.theme;
    let title = e.font.as_deref() == Some("title");
    let font = match e.font.as_deref() {
        Some("title") => t.title,
        Some(f) => f,
        None => t.font,
    };
    Letters {
        size: (size * t.scale).clamp(1.0, 800.0),
        weight: e.weight.unwrap_or(if title { 700.0 } else { t.weight }),
        font: font.into(),
        color,
        outline: e.outline.unwrap_or(0.0),
    }
}

fn cased(skin: &Skin, e: &Element, words: &str) -> String {
    if skin.theme.capitals && matches!(e.kind, Kind::Button)
        || skin.theme.capitals && e.font.as_deref() == Some("title")
    {
        words.to_uppercase()
    } else {
        words.into()
    }
}

/// The size of words in units of the screen.
pub fn measure(
    ctx: &egui::Context,
    root: &Path,
    skin: &Skin,
    e: &Element,
    words: &str,
    wide: f32,
) -> Vec2 {
    let l = letters(skin, e, usual_size(e), Color32::WHITE);
    // Ready before the fonts are borrowed, because it asks for them too.
    let j = job(
        ctx,
        root,
        &cased(skin, e, words),
        &l,
        wide,
        egui::Align::Min,
    );
    let g = ctx.fonts_mut(|f| f.layout_job(j));
    // A little more, as letters are rounded to pixels at every size.
    vec2(g.size().x.ceil() + 2.0, g.size().y.ceil())
}

impl Canvas<'_> {
    fn at(&self, r: Rect) -> Rect {
        Rect::from_min_size(
            self.origin + r.min.to_vec2() * self.scale,
            r.size() * self.scale,
        )
    }
    fn color(&self, p: Paint) -> Color32 {
        self.skin.color(p, self.alpha)
    }
    fn role(&self, r: Role) -> Color32 {
        self.color(Paint::role(r))
    }

    /// What lies behind the elements of a screen.
    pub fn behind(&self, s: &Screen, area: Rect) {
        if let Some(t) = (!s.picture.is_empty())
            .then(|| picture_texture(self.p.ctx(), self.root, &s.picture))
            .flatten()
        {
            let c = Color32::WHITE.gamma_multiply(self.alpha);
            self.texture(&t, area, Fit::Cover, Shape::Round, 0.0, c);
        }
        if let Some(b) = s.behind {
            let f = Fill {
                from: self.color(b),
                to: self.color(s.behind_to.unwrap_or(b)),
                turn: 0.0,
            };
            fill(
                &self.p,
                &[
                    area.left_top(),
                    area.right_top(),
                    area.right_bottom(),
                    area.left_bottom(),
                ],
                area,
                f,
                None,
            );
        }
    }

    fn texture(
        &self,
        t: &TextureHandle,
        r: Rect,
        fit: Fit,
        shape: Shape,
        corner: f32,
        tint: Color32,
    ) {
        let (have, want) = (
            t.resolution_vec2().x / t.resolution_vec2().y.max(1.0),
            r.width() / r.height().max(0.001),
        );
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let (r, uv) = match fit {
            Fit::Stretch => (r, whole),
            Fit::Cover => (
                r,
                Rect::from_center_size(
                    pos2(0.5, 0.5),
                    if have > want {
                        vec2(want / have, 1.0)
                    } else {
                        vec2(1.0, have / want)
                    },
                ),
            ),
            Fit::Contain => (
                Rect::from_center_size(
                    r.center(),
                    if have > want {
                        vec2(r.width(), r.width() / have)
                    } else {
                        vec2(r.height() * have, r.height())
                    },
                ),
                whole,
            ),
        };
        fill(
            &self.p,
            &outline(shape, r, corner),
            r,
            Fill::plain(tint),
            Some((t.id(), uv)),
        );
    }

    fn words(&self, r: Rect, words: &str, l: &Letters, align: Align, wrap: bool) -> Rect {
        let side = [egui::Align::Min, egui::Align::Center, egui::Align::Max][align as usize];
        let wide = if wrap { r.width() + 1.0 } else { f32::INFINITY };
        let g: Arc<Galley> = self
            .p
            .layout_job(job(self.p.ctx(), self.root, words, l, wide, side));
        let y = r.center().y - g.size().y * 0.5;
        let x = [r.left(), r.center().x, r.right()][align as usize];
        // A galley starts at its anchor, which is its middle or end when it isn't to the left.
        let at = pos2(x, y);
        if l.outline > 0.0 {
            // Dark letters, as some themes have, need a pale edge.
            let pale =
                l.color.r() as f32 * 0.3 + l.color.g() as f32 * 0.59 + l.color.b() as f32 * 0.11
                    < l.color.a() as f32 * 0.4;
            let much = (l.color.a() as f32 * 0.8) as u8;
            let dark = if pale {
                Color32::from_white_alpha(much)
            } else {
                Color32::from_black_alpha(much)
            };
            let w = l.outline * self.scale;
            for i in 0..12 {
                self.p.galley_with_override_text_color(
                    at + Vec2::angled(std::f32::consts::TAU * i as f32 / 12.0) * w,
                    g.clone(),
                    dark,
                );
            }
        }
        self.p.galley(at, g.clone(), l.color);
        g.rect.translate(at.to_vec2())
    }

    /// A shape with its shadow, shine, colours and line. Gives back its corner.
    #[allow(clippy::too_many_arguments)]
    fn body(
        &self,
        e: &Element,
        r: Rect,
        usual: Option<Paint>,
        line: Option<Paint>,
        lit: f32,
        lifted: bool,
    ) {
        let t = self.skin.theme;
        let shape = e.shape.unwrap_or(t.shape);
        let corner = e.corner.unwrap_or(t.corner) * self.scale;
        let points = outline(shape, r, corner);
        let inside = e.fill.or(usual).filter(|f| f.solid > 0);
        let shadow = e.shadow.unwrap_or(if lifted { t.shadow } else { 0.0 }) * self.scale;
        if shadow > 0.0 && inside.is_some() {
            if t.hard {
                let moved: Vec<Pos2> = points.iter().map(|p| *p + vec2(0.0, shadow)).collect();
                fill(
                    &self.p,
                    &moved,
                    r.translate(vec2(0.0, shadow)),
                    Fill::plain(Color32::from_black_alpha((110.0 * self.alpha) as u8)),
                    None,
                );
            } else {
                let moved: Vec<Pos2> = points
                    .iter()
                    .map(|p| *p + vec2(0.0, shadow * 0.25))
                    .collect();
                soft(
                    &self.p,
                    &moved,
                    r,
                    shadow,
                    Color32::from_black_alpha((90.0 * self.alpha) as u8),
                );
            }
        }
        let glow = e.glow.unwrap_or(t.glow * lit) * self.scale;
        if glow > 0.0 {
            let c = e
                .line
                .or(e.fill)
                .filter(|p| p.solid > 0 && e.glow.is_some())
                .unwrap_or(Paint::role(Role::Accent))
                .with(100);
            soft(
                &self.p,
                &points,
                r,
                glow * 1.6,
                self.color(c).gamma_multiply(0.42),
            );
        }
        if let Some(f) = inside {
            let to = e.fade_to.unwrap_or(f);
            let warm = |c: Color32| {
                c.lerp_to_gamma(
                    self.role(Role::Accent).gamma_multiply(c.a() as f32 / 255.0),
                    lit * 0.16,
                )
            };
            fill(
                &self.p,
                &points,
                r,
                Fill {
                    from: warm(self.color(f)),
                    to: warm(self.color(to)),
                    turn: e.turn,
                },
                None,
            );
        }
        let width = e
            .line_width
            .unwrap_or(if line.is_some() || e.line.is_some() {
                t.line_width.max(if e.line.is_some() { 2.0 } else { 0.0 })
            } else {
                0.0
            })
            * self.scale;
        if let Some(c) = e.line.or(line).filter(|_| width > 0.0) {
            let c = self
                .color(c)
                .lerp_to_gamma(self.role(Role::Accent), lit * 0.85);
            self.p
                .add(egui::Shape::closed_line(points, Stroke::new(width, c)));
        }
    }

    /// A picture or icon by its name.
    fn picture(
        &self,
        name: &str,
        r: Rect,
        fit: Fit,
        shape: Shape,
        corner: f32,
        tint: Option<Color32>,
    ) -> bool {
        if let Some(n) = name.strip_prefix("badge:") {
            return self.badge(n, r, None).is_some();
        }
        let found = match name.strip_prefix("icon:") {
            Some(i) => icon_texture(
                self.p.ctx(),
                i,
                r.height().min(r.width()) * self.p.pixels_per_point(),
            ),
            None => picture_texture(self.p.ctx(), self.root, name),
        };
        let Some(t) = found else { return false };
        let plain = Color32::WHITE.gamma_multiply(self.alpha);
        self.texture(
            &t,
            r,
            fit,
            shape,
            corner,
            tint.unwrap_or(if name.starts_with("icon:") {
                self.role(Role::Ink)
            } else {
                plain
            }),
        );
        true
    }

    /// A badge at a moment of its timeline. Nothing if there is no such badge, and false while its pictures are being made.
    fn badge(&self, name: &str, r: Rect, age: Option<f32>) -> Option<bool> {
        let b = badge::play::find(self.p.ctx(), self.root, name)?;
        let scale = r.width().min(r.height()) / (badge::play::FIELD * 2.0);
        let Some(pictures) = badge::play::pictures(
            self.p.ctx(),
            &b,
            scale * self.p.pixels_per_point(),
            self.wait,
        ) else {
            self.p.ctx().request_repaint();
            return Some(false);
        };
        badge::play::draw(&self.p, &b, &pictures, r.center(), scale, self.alpha, age);
        Some(true)
    }

    /// The mark of what is chosen with keys or a gamepad.
    fn chosen(&self, e: &Element, r: Rect, lit: f32) {
        let w = 3.0 * self.scale;
        let corner = (e.corner.unwrap_or(self.skin.theme.corner)) * self.scale + w * 2.0;
        let points = outline(
            e.shape.unwrap_or(self.skin.theme.shape),
            r.expand(w * 2.0),
            corner,
        );
        self.p.add(egui::Shape::closed_line(
            points,
            Stroke::new(w, self.role(Role::Accent).gamma_multiply(lit)),
        ));
    }

    /// One element in its place, without what lies in it.
    pub fn element(&self, e: &Element, place: &layout::Placed, known: &Known, now: &Now) {
        let t = self.skin.theme;
        let mut c = Canvas {
            p: self.p.with_clip_rect(
                self.at(place.clip)
                    .expand(if place.scrolls.is_some() { 0.0 } else { 4000.0 })
                    .intersect(self.p.clip_rect()),
            ),
            ..*self
        };
        let mut r = self.at(place.rect);
        let time = self.time as f32;
        c.alpha *= place.alpha;
        match e.moves {
            Moves::Pulse => r = r.scale_from_center(1.0 + 0.035 * (time * 3.4).sin()),
            Moves::Float => r = r.translate(vec2(0.0, (time * 1.7).sin() * 7.0 * self.scale)),
            Moves::Blink => c.alpha *= 0.25 + 0.75 * (0.5 + 0.5 * (time * 4.2).cos()),
            _ => {}
        }
        if !c.p.clip_rect().intersects(r.expand(60.0 * self.scale)) {
            return;
        }
        let lit = now.lit;
        let ink = e.color.unwrap_or(Paint::role(Role::Ink));
        let size = usual_size(e) * self.scale;
        let words = cased(&self.skin, e, &known.words(&e.text));
        let picture = known.words(&e.picture);
        let corner = e.corner.unwrap_or(t.corner) * self.scale;
        match e.kind {
            Kind::Box => {
                let (f, l) = match e.style {
                    Style::Main => (
                        Some(self.skin.panel()),
                        (t.line_width > 0.0).then_some(Paint::role(Role::Line)),
                    ),
                    Style::Quiet => (Some(Paint::role(Role::Field)), None),
                    _ => (None, None),
                };
                c.body(e, r, f, l, 0.0, e.style == Style::Main);
                if !picture.is_empty() {
                    c.picture(
                        &picture,
                        r,
                        e.fit,
                        e.shape.unwrap_or(t.shape),
                        corner,
                        e.color.map(|p| c.color(p)),
                    );
                }
                if !words.is_empty() {
                    c.words(
                        r.shrink(12.0 * self.scale),
                        &words,
                        &letters(&self.skin, e, size, c.color(ink)),
                        e.align.unwrap_or(Align::Center),
                        e.wrap,
                    );
                }
            }
            Kind::Text => {
                c.body(e, r, None, None, 0.0, false);
                let pad = if e.fill.is_some() {
                    14.0 * self.scale
                } else {
                    0.0
                };
                c.words(
                    r.shrink2(vec2(pad.min(r.width() * 0.5), 0.0)),
                    &words,
                    &letters(&self.skin, e, size, c.color(ink)),
                    e.align.unwrap_or(if e.at.sides().0 < 0 {
                        Align::Left
                    } else if e.at.sides().0 > 0 {
                        Align::Right
                    } else {
                        Align::Center
                    }),
                    e.wrap,
                );
            }
            Kind::Picture => {
                let shape = e.shape.unwrap_or(Shape::Round);
                if e.fill.is_some() || e.line.is_some() {
                    c.body(e, r, None, None, 0.0, false);
                }
                let inner = if e.pad.is_some() {
                    r.shrink(e.pad.unwrap_or(0.0) * self.scale)
                } else {
                    r
                };
                if !c.picture(
                    &picture,
                    inner,
                    e.fit,
                    shape,
                    e.corner.unwrap_or(0.0) * self.scale,
                    e.color.map(|p| c.color(p)),
                ) && !picture.is_empty()
                {
                    // A file that isn't there.
                    let s = Stroke::new(1.5, c.role(Role::Muted).gamma_multiply(0.7));
                    c.p.rect_stroke(r, 0.0, s, egui::StrokeKind::Inside);
                    c.p.line_segment([r.left_top(), r.right_bottom()], s);
                    c.p.line_segment([r.right_top(), r.left_bottom()], s);
                }
            }
            Kind::Badge => {
                if c.badge(&picture, r, now.age).is_none() && !picture.is_empty() {
                    let s = Stroke::new(1.5, c.role(Role::Muted).gamma_multiply(0.7));
                    c.p.circle_stroke(r.center(), r.width().min(r.height()) * 0.4, s);
                }
                if !words.is_empty() {
                    c.words(
                        r,
                        &words,
                        &letters(&self.skin, e, size, c.color(ink)),
                        Align::Center,
                        false,
                    );
                }
            }
            Kind::Button => {
                let (f, l, on) = match e.style {
                    Style::Main => (Some(Paint::role(Role::Accent)), None, Role::OnAccent),
                    Style::Plain => (
                        Some(Paint::role(Role::Field).with(t.solid.max(80))),
                        Some(Paint::role(Role::Line)),
                        Role::Ink,
                    ),
                    Style::Quiet | Style::Bare => (None, None, Role::Ink),
                };
                if now.down {
                    r = if t.hard {
                        r.translate(vec2(0.0, t.shadow * 0.6 * self.scale))
                    } else {
                        r.scale_from_center(0.975)
                    };
                } else {
                    r = r.scale_from_center(1.0 + 0.018 * lit);
                }
                if e.style == Style::Main && lit > 0.0 && e.fill.is_none() {
                    // A bright button gets brighter instead.
                    c.body(
                        &Element {
                            glow: Some(e.glow.unwrap_or(0.0).max(18.0 * lit)),
                            line: e.line,
                            ..e.clone()
                        },
                        r,
                        f,
                        l,
                        0.0,
                        t.hard && !now.down,
                    );
                    let a = (30.0 * lit * c.alpha) as u8;
                    fill(
                        &c.p,
                        &outline(e.shape.unwrap_or(t.shape), r, corner),
                        r,
                        Fill::plain(Color32::from_white_alpha(a)),
                        None,
                    );
                } else {
                    c.body(e, r, f, l, lit, t.hard && !now.down && f.is_some());
                }
                let mut color = c.color(e.color.unwrap_or(Paint::role(on)));
                if matches!(e.style, Style::Quiet | Style::Bare) {
                    color = color.lerp_to_gamma(c.role(Role::Accent), lit);
                }
                let align = e.align.unwrap_or(Align::Center);
                let pad = if e.style == Style::Bare {
                    0.0
                } else {
                    26.0 * self.scale
                };
                let mut inner = r.shrink2(vec2(pad.min(r.width() * 0.5), 0.0));
                let l = letters(&self.skin, e, size, color);
                if !picture.is_empty() {
                    let side = if words.is_empty() {
                        r.height().min(r.width()) * 0.56
                    } else {
                        l.size * 1.15
                    };
                    if words.is_empty() {
                        c.picture(
                            &picture,
                            Rect::from_center_size(
                                r.center(),
                                if picture.starts_with("icon:") {
                                    Vec2::splat(side)
                                } else {
                                    r.size()
                                },
                            ),
                            e.fit,
                            Shape::Round,
                            0.0,
                            picture.starts_with("icon:").then_some(color),
                        );
                    } else {
                        let gap = l.size * 0.45;
                        let wide = self
                            .p
                            .layout_job(job(
                                self.p.ctx(),
                                self.root,
                                &words,
                                &l,
                                f32::INFINITY,
                                egui::Align::Min,
                            ))
                            .size()
                            .x;
                        let from = match align {
                            Align::Left => inner.left(),
                            Align::Center => inner.center().x - (wide + side + gap) * 0.5,
                            Align::Right => inner.right() - wide - side - gap,
                        };
                        c.picture(
                            &picture,
                            Rect::from_center_size(
                                pos2(from + side * 0.5, r.center().y),
                                Vec2::splat(side),
                            ),
                            e.fit,
                            Shape::Round,
                            0.0,
                            picture.starts_with("icon:").then_some(color),
                        );
                        inner = Rect::from_min_max(
                            pos2(from + side + gap, r.top()),
                            pos2(from + side + gap + wide, r.bottom()),
                        );
                    }
                }
                if e.style == Style::Quiet && lit > 0.0 {
                    // A small mark that slides in beside the words.
                    let (w, h) = (5.0 * self.scale, r.height() * 0.5 * lit);
                    let m = Rect::from_center_size(pos2(r.left() + w, r.center().y), vec2(w, h));
                    fill(
                        &c.p,
                        &outline(t.shape, m, w),
                        m,
                        Fill::plain(c.role(Role::Accent)),
                        None,
                    );
                }
                if !words.is_empty() {
                    c.words(
                        inner,
                        &words,
                        &l,
                        if picture.is_empty() {
                            align
                        } else {
                            Align::Left
                        },
                        e.wrap,
                    );
                }
                if now.chosen && matches!(e.style, Style::Main | Style::Bare) {
                    c.chosen(e, r, lit);
                }
            }
            Kind::Bar => c.bar(e, r, known, now, &words, &picture),
            Kind::Ring => {
                let wide = e.line_width.unwrap_or(10.0) * self.scale;
                let radius = (r.width().min(r.height()) - wide) * 0.5;
                let arc = |from: f32, part: f32| -> Vec<Pos2> {
                    let n = (64.0 * part).ceil().max(2.0) as usize;
                    (0..=n)
                        .map(|i| {
                            r.center()
                                + Vec2::angled(
                                    (from + part * i as f32 / n as f32 - 0.25)
                                        * std::f32::consts::TAU,
                                ) * radius
                        })
                        .collect()
                };
                if let Some(f) = e.fill {
                    let d = Rect::from_center_size(r.center(), Vec2::splat(radius * 2.0));
                    fill(
                        &c.p,
                        &outline(Shape::Oval, d, 0.0),
                        d,
                        Fill {
                            from: c.color(f),
                            to: c.color(e.fade_to.unwrap_or(f)),
                            turn: e.turn,
                        },
                        None,
                    );
                }
                c.p.add(egui::Shape::line(
                    arc(0.0, 1.0),
                    Stroke::new(wide, c.color(e.line.unwrap_or(Paint::role(Role::Field)))),
                ));
                if now.part > 0.002 {
                    c.p.add(egui::Shape::line(
                        arc(0.0, now.part),
                        Stroke::new(wide, c.color(e.color.unwrap_or(Paint::role(Role::Accent)))),
                    ));
                }
                let inner = Rect::from_center_size(r.center(), Vec2::splat(radius * 1.1));
                if !picture.is_empty() {
                    c.picture(
                        &picture,
                        inner.shrink(radius * 0.12),
                        e.fit,
                        Shape::Oval,
                        0.0,
                        None,
                    );
                }
                if !words.is_empty() {
                    c.words(
                        inner,
                        &words,
                        &letters(&self.skin, e, size, c.role(Role::Ink)),
                        Align::Center,
                        false,
                    );
                }
            }
            Kind::Slider | Kind::Switch | Kind::Choice => c.setting(e, r, known, now, &words),
            Kind::Key if !e.does.is_empty() => c.setting(e, r, known, now, &words),
            Kind::Key => {
                let k = key_words(e, known);
                let used = c.cap(r, &k, false, e.align == Some(Align::Right), lit, size);
                if !words.is_empty() {
                    let gap = 14.0 * self.scale;
                    c.words(
                        Rect::from_min_max(pos2(used.right() + gap, r.top()), r.max),
                        &words,
                        &letters(&self.skin, e, size, c.color(ink)),
                        Align::Left,
                        false,
                    );
                }
            }
            Kind::Input => {
                c.body(
                    e,
                    r,
                    Some(Paint::role(Role::Field)),
                    Some(Paint::role(if now.busy {
                        Role::Accent
                    } else {
                        Role::Line
                    })),
                    lit,
                    false,
                );
                let value = known.get(&e.value).map(|v| plain(&v)).unwrap_or_default();
                let inner = r.shrink2(vec2((20.0 * self.scale).min(r.width() * 0.5), 0.0));
                let empty = value.is_empty();
                let l = letters(
                    &self.skin,
                    e,
                    size,
                    if empty {
                        c.role(Role::Muted)
                    } else {
                        c.color(ink)
                    },
                );
                let end = c.words(
                    inner,
                    if empty { &words } else { &value },
                    &l,
                    e.align.unwrap_or(Align::Left),
                    false,
                );
                if now.busy && (self.time * 1.8).fract() < 0.6 {
                    let x = if empty {
                        end.left()
                    } else {
                        end.right() + 2.0 * self.scale
                    };
                    c.p.line_segment(
                        [
                            pos2(x, r.center().y - size * 0.55),
                            pos2(x, r.center().y + size * 0.55),
                        ],
                        Stroke::new(2.0 * self.scale, c.role(Role::Accent)),
                    );
                }
                if now.chosen {
                    c.chosen(e, r, lit);
                }
            }
        }
        if e.moves == Moves::Shine {
            let at = (time * 0.32).fract() * 2.6 - 0.8;
            let (w, k) = (r.height() * 0.5, r.height() * 0.5);
            let x = r.left() + r.width() * at;
            let p = c.p.with_clip_rect(r.intersect(c.p.clip_rect()));
            let mut m = Mesh::default();
            let light = Color32::from_white_alpha((70.0 * c.alpha) as u8);
            for (dx, color) in [
                (-w, Color32::TRANSPARENT),
                (0.0, light),
                (w, Color32::TRANSPARENT),
            ] {
                m.colored_vertex(pos2(x + dx + k, r.top()), color);
                m.colored_vertex(pos2(x + dx - k, r.bottom()), color);
            }
            for i in [0, 2] {
                m.add_triangle(i, i + 1, i + 2);
                m.add_triangle(i + 1, i + 2, i + 3);
            }
            p.add(m);
        }
        if place.more > 1.0 {
            // How far it is scrolled is where its inside is, which the caller draws.
            let w = 6.0 * self.scale;
            let whole = place.rect.height() + place.more;
            let long = r.height() * place.rect.height() / whole;
            let bar = Rect::from_min_size(
                pos2(
                    r.right() - w * 1.6,
                    r.top() + (r.height() - long) * now.part.clamp(0.0, 1.0),
                ),
                vec2(w, long),
            );
            fill(
                &c.p,
                &outline(Shape::Round, bar, w),
                bar,
                Fill::plain(c.role(Role::Muted).gamma_multiply(0.6)),
                None,
            );
        }
    }

    fn bar(&self, e: &Element, r: Rect, known: &Known, now: &Now, words: &str, picture: &str) {
        let t = self.skin.theme;
        let full = e.color.unwrap_or(Paint::role(Role::Accent));
        let parts = match e.parts {
            0 if !picture.is_empty() => {
                known.number(&e.max).unwrap_or(1.0).round().clamp(1.0, 40.0) as u32
            }
            n => n,
        };
        let empty = e
            .fill
            .unwrap_or(Paint::role(Role::Field).with(t.solid.min(85)));
        let tall = r.height() > r.width() * 1.5;
        if parts > 0 {
            let gap = e.gap.unwrap_or(5.0) * self.scale;
            let n = parts as f32;
            let one = if tall {
                vec2(r.width(), (r.height() - gap * (n - 1.0)) / n)
            } else {
                vec2((r.width() - gap * (n - 1.0)) / n, r.height())
            };
            for i in 0..parts {
                let step = (if tall { one.y } else { one.x } + gap) * i as f32;
                let q = if tall {
                    Rect::from_min_size(pos2(r.left(), r.bottom() - one.y - step), one)
                } else {
                    Rect::from_min_size(r.min + vec2(step, 0.0), one)
                };
                let much = (now.part * n - i as f32).clamp(0.0, 1.0);
                let cut = if tall {
                    Rect::from_min_max(pos2(q.left(), q.bottom() - q.height() * much), q.max)
                } else {
                    Rect::from_min_max(q.min, pos2(q.left() + q.width() * much, q.bottom()))
                };
                let top = Canvas {
                    p: self.p.with_clip_rect(cut.intersect(self.p.clip_rect())),
                    ..*self
                };
                if picture.is_empty() {
                    let points = outline(
                        e.shape.unwrap_or(t.shape),
                        q,
                        e.corner.unwrap_or(t.corner) * self.scale,
                    );
                    fill(&self.p, &points, q, Fill::plain(self.color(empty)), None);
                    if much > 0.0 {
                        fill(
                            &top.p,
                            &points,
                            q,
                            Fill {
                                from: self.color(full),
                                to: self.color(e.fade_to.unwrap_or(full)),
                                turn: e.turn,
                            },
                            None,
                        );
                    }
                } else {
                    // An icon sits on a dark copy of itself, so that it can be seen in front of anything.
                    self.picture(
                        picture,
                        q.expand(1.5 * self.scale),
                        Fit::Contain,
                        Shape::Round,
                        0.0,
                        Some(Color32::from_black_alpha((120.0 * self.alpha) as u8)),
                    );
                    self.picture(
                        picture,
                        q,
                        Fit::Contain,
                        Shape::Round,
                        0.0,
                        Some(self.color(empty)),
                    );
                    if much > 0.0 {
                        top.picture(
                            picture,
                            q,
                            Fit::Contain,
                            Shape::Round,
                            0.0,
                            if picture.starts_with("icon:") {
                                Some(self.color(full))
                            } else {
                                None
                            },
                        );
                    }
                }
            }
            return;
        }
        self.body(
            &Element {
                fill: Some(empty),
                fade_to: None,
                ..e.clone()
            },
            r,
            None,
            (t.line_width > 0.0).then_some(Paint::role(Role::Line)),
            0.0,
            false,
        );
        let inner = r.shrink(
            ((if t.line_width > 3.0 {
                t.line_width
            } else {
                t.line_width + 1.0
            }) * self.scale)
                .min(r.height() * 0.3),
        );
        let corner = (e.corner.unwrap_or(t.corner) * self.scale
            - (r.width() - inner.width()) * 0.5)
            .max(0.0);
        let part = |much: f32| {
            if tall {
                Rect::from_min_max(
                    pos2(inner.left(), inner.bottom() - inner.height() * much),
                    inner.max,
                )
            } else {
                Rect::from_min_max(
                    inner.min,
                    pos2(inner.left() + inner.width() * much, inner.bottom()),
                )
            }
        };
        let piece = |much: f32, f: Fill| {
            let q = part(much);
            if much > 0.001 {
                fill(
                    &self.p,
                    &outline(e.shape.unwrap_or(t.shape), q, corner),
                    q,
                    f,
                    None,
                );
            }
        };
        if now.trail > now.part + 0.002 {
            piece(
                now.trail,
                Fill::plain(self.role(Role::Ink).gamma_multiply(0.75)),
            );
        }
        piece(
            now.part,
            Fill {
                from: self.color(full),
                to: self.color(e.fade_to.unwrap_or(full)),
                turn: e.turn,
            },
        );
        if !words.is_empty() {
            let l = Letters {
                outline: e.outline.unwrap_or(2.0),
                ..letters(
                    &self.skin,
                    e,
                    usual_size(e) * self.scale,
                    Color32::WHITE.gamma_multiply(self.alpha),
                )
            };
            self.words(
                r.shrink2(vec2((10.0 * self.scale).min(r.width() * 0.5), 0.0)),
                words,
                &l,
                e.align.unwrap_or(Align::Center),
                false,
            );
        }
    }

    /// A key as it is on a keyboard or gamepad. Gives back where it is.
    fn cap(&self, r: Rect, words: &str, busy: bool, right: bool, lit: f32, size: f32) -> Rect {
        let t = self.skin.theme;
        let l = Letters {
            size: size * t.scale * 0.92,
            weight: 650.0,
            font: t.font.into(),
            color: self.role(if busy { Role::OnAccent } else { Role::Ink }),
            outline: 0.0,
        };
        let g = self.p.layout_job(job(
            self.p.ctx(),
            self.root,
            words,
            &l,
            f32::INFINITY,
            egui::Align::Min,
        ));
        let h = (size * 1.75).min(r.height());
        let w = (g.size().x + size * 0.9).max(h);
        let k = Rect::from_min_size(
            pos2(
                if right { r.right() - w } else { r.left() },
                r.center().y - h * 0.5,
            ),
            vec2(w, h),
        );
        let corner = (h * 0.22).min(t.corner * self.scale);
        let low = k.translate(vec2(0.0, 3.0 * self.scale));
        fill(
            &self.p,
            &outline(Shape::Round, low, corner),
            low,
            Fill::plain(
                self.role(Role::Line)
                    .lerp_to_gamma(Color32::from_black_alpha((255.0 * self.alpha) as u8), 0.35),
            ),
            None,
        );
        let points = outline(Shape::Round, k, corner);
        fill(
            &self.p,
            &points,
            k,
            Fill::plain(self.role(if busy { Role::Accent } else { Role::Field })),
            None,
        );
        self.p.add(egui::Shape::closed_line(
            points,
            Stroke::new(
                1.5 * self.scale,
                self.role(Role::Line)
                    .lerp_to_gamma(self.role(Role::Accent), lit),
            ),
        ));
        self.words(k, words, &l, Align::Center, false);
        k
    }

    /// A line of a settings menu: words on the left, and what can be changed on the right.
    fn setting(&self, e: &Element, r: Rect, known: &Known, now: &Now, words: &str) {
        let t = self.skin.theme;
        let lit = now.lit;
        let s = self.scale;
        let value = known.get(&e.value);
        if lit > 0.0 && !words.is_empty() {
            let f = self.role(Role::Accent).gamma_multiply(0.14 * lit);
            fill(
                &self.p,
                &outline(t.shape, r, t.corner * 0.6 * s),
                r,
                Fill::plain(f),
                None,
            );
            if now.chosen {
                let m = Rect::from_min_size(
                    r.min + vec2(0.0, r.height() * 0.2),
                    vec2(5.0 * s, r.height() * 0.6),
                );
                fill(
                    &self.p,
                    &outline(t.shape, m, 3.0 * s),
                    m,
                    Fill::plain(self.role(Role::Accent)),
                    None,
                );
            }
        }
        let size = usual_size(e) * s;
        let l = letters(
            &self.skin,
            e,
            size,
            self.color(e.color.unwrap_or(Paint::role(Role::Ink))),
        );
        let pad = if words.is_empty() { 0.0 } else { 20.0 * s };
        let inner = r.shrink2(vec2(pad.min(r.width() * 0.5), 0.0));
        let room = if words.is_empty() {
            inner
        } else {
            Rect::from_min_max(pos2(inner.left() + inner.width() * 0.5, r.top()), inner.max)
        };
        if !words.is_empty() {
            self.words(inner, words, &l, Align::Left, false);
        }
        let accent = self.role(Role::Accent);
        let field = e.fill.map_or_else(
            || {
                self.role(Role::Field)
                    .lerp_to_gamma(self.role(Role::Line), 0.35)
            },
            |f| self.color(f),
        );
        match e.kind {
            Kind::Slider => {
                let track = track(e, r, s);
                let h = track.height();
                fill(
                    &self.p,
                    &outline(Shape::Round, track, h),
                    track,
                    Fill::plain(field),
                    None,
                );
                let on = Rect::from_min_max(
                    track.min,
                    pos2(track.left() + track.width() * now.part, track.bottom()),
                );
                fill(
                    &self.p,
                    &outline(Shape::Round, on, h),
                    on,
                    Fill::plain(accent),
                    None,
                );
                let side = (if now.down { 26.0 } else { 22.0 + 4.0 * lit }) * s;
                let knob =
                    Rect::from_center_size(pos2(on.right(), track.center().y), Vec2::splat(side));
                let corner = if t.corner < 1.0 { 0.0 } else { side };
                soft(
                    &self.p,
                    &outline(Shape::Round, knob, corner),
                    knob,
                    8.0 * s,
                    Color32::from_black_alpha((70.0 * self.alpha) as u8),
                );
                fill(
                    &self.p,
                    &outline(Shape::Round, knob, corner),
                    knob,
                    Fill::plain(self.role(Role::Ink)),
                    None,
                );
                let small = Letters {
                    size: l.size * 0.86,
                    color: self.role(Role::Muted),
                    ..letters(&self.skin, e, size, accent)
                };
                self.words(room, &slider_words(e, known), &small, Align::Right, false);
            }
            Kind::Switch => {
                let (h, w) = (32.0 * s, 60.0 * s);
                let b = Rect::from_min_size(
                    pos2(
                        if words.is_empty() {
                            room.left()
                        } else {
                            room.right() - w
                        },
                        r.center().y - h * 0.5,
                    ),
                    vec2(w, h),
                );
                let corner = if t.corner < 1.0 { 0.0 } else { h };
                fill(
                    &self.p,
                    &outline(Shape::Round, b, corner),
                    b,
                    Fill::plain(field.lerp_to_gamma(accent, now.part)),
                    None,
                );
                let side = h - 8.0 * s;
                let k = Rect::from_center_size(
                    pos2(b.left() + h * 0.5 + (w - h) * now.part, b.center().y),
                    Vec2::splat(side),
                );
                fill(
                    &self.p,
                    &outline(Shape::Round, k, corner),
                    k,
                    Fill::plain(
                        self.role(Role::Ink)
                            .lerp_to_gamma(self.role(Role::OnAccent), now.part),
                    ),
                    None,
                );
            }
            Kind::Choice => {
                let v = value.map(|v| plain(&v)).unwrap_or_default();
                let now_words = e
                    .options
                    .iter()
                    .map(|o| option(o))
                    .find(|o| o.0 == v)
                    .map_or(v.clone(), |o| o.1.into());
                let side = size * 0.9;
                for (name, x) in [
                    ("icon:left", room.left() + side * 0.5),
                    ("icon:right", room.right() - side * 0.5),
                ] {
                    self.picture(
                        name,
                        Rect::from_center_size(pos2(x, r.center().y), Vec2::splat(side)),
                        Fit::Contain,
                        Shape::Round,
                        0.0,
                        Some(self.role(Role::Muted).lerp_to_gamma(accent, lit)),
                    );
                }
                self.words(room, &now_words, &l, Align::Center, false);
            }
            _ => {
                let k = if now.busy {
                    "...".into()
                } else {
                    key_words(e, known)
                };
                self.cap(room, &k, now.busy, !words.is_empty(), lit, size);
            }
        }
    }
}

/// The key for the action of an element. In a list the action may come from the entry.
pub fn key_words(e: &Element, known: &Known) -> String {
    let action = known.words(&e.action);
    known
        .get(&format!("key:{action}"))
        .map_or(action, |v| plain(&v))
}

/// A choice of a list: "low" or "low=Low quality".
pub fn option(text: &str) -> (&str, &str) {
    text.split_once('=').unwrap_or((text, text))
}

/// The line that the knob of a slider runs on, for an element that is at `r` in points.
pub fn track(e: &Element, r: Rect, scale: f32) -> Rect {
    let pad = if e.text.is_empty() { 11.0 } else { 20.0 } * scale;
    let from = if e.text.is_empty() {
        r.left() + pad
    } else {
        r.left() + pad + (r.width() - 2.0 * pad) * 0.5
    };
    let to = (r.right() - pad - 84.0 * scale).max(from + 10.0 * scale);
    Rect::from_min_max(
        pos2(from, r.center().y - 4.0 * scale),
        pos2(to, r.center().y + 4.0 * scale),
    )
}

fn slider_words(e: &Element, known: &Known) -> String {
    let v = known.get(&e.value).map_or(0.0, |v| number(&v));
    let most = known.number(&e.max).unwrap_or(1.0);
    if e.min >= 0.0 && most <= 2.0 && !(e.step >= 0.5) {
        return format!("{:.0}%", v * 100.0);
    }
    plain(&serde_json::json!((v * 100.0).round() / 100.0))
}

/// How a screen looks while it comes in: how solid it is, how far it is moved in units, and its size.
pub fn entering(how: Enter, part: f32) -> (f32, Vec2, f32) {
    let t = 1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3);
    match how {
        Enter::None => (1.0, Vec2::ZERO, 1.0),
        Enter::Fade => (t, Vec2::ZERO, 1.0),
        Enter::Rise => (t, vec2(0.0, 60.0 * (1.0 - t)), 1.0),
        Enter::Slide => (t, vec2(-160.0 * (1.0 - t), 0.0), 1.0),
        Enter::Grow => (t, Vec2::ZERO, 0.92 + 0.08 * t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_go_around_once() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 60.0));
        for (shape, _) in Shape::ALL {
            for corner in [0.0, 8.0, 500.0] {
                let p = outline(*shape, r, corner);
                let area: f32 = (0..p.len())
                    .map(|i| (p[i], p[(i + 1) % p.len()]))
                    .map(|(a, b)| a.x * b.y - b.x * a.y)
                    .sum::<f32>()
                    * 0.5;
                // Above 0 means clockwise with Y down.
                assert!(
                    area > 0.45 * r.area() && area <= r.area() * 1.001,
                    "{shape:?} {corner}: {area}"
                );
                assert!(p.iter().all(|p| r.expand(0.1).contains(*p)));
            }
        }
    }

    #[test]
    fn icons_and_fonts_can_be_drawn() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |_| {})
            .textures_delta
            .clear();
        for (i, (name, ..)) in ICONS_ALL.iter().enumerate() {
            assert!(!ICONS_ALL[..i].iter().any(|o| o.0 == *name), "{name}");
            let t = icon_texture(&ctx, name, 60.0).unwrap();
            assert!((60..100).contains(&t.resolution()[0]));
        }
        for f in &FONTS[1..] {
            assert!(readable(f.2), "{}", f.0);
        }
    }
}

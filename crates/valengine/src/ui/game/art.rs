//! The drawings, fonts and moving materials of the game's own display, read from Game.hud. Every panel of the game is designed on a
//! screen of 1080 lines: here everything is given in those units.
use crate::assets::materials::Texture;
use crate::assets::reader::{FileReader, Result};
use crate::audio::event::{SoundEvent, read_events};
use crate::render::gpu;
use crate::ui::fonts::{Font, Fonts};
use crate::ui::list::{At, Color, List, Material, WHITE, rgba};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use wgpu::{Device, Queue, TextureView};

/// A color as the game writes it, in linear numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn color(r: f32, g: f32, b: f32, a: f32) -> HudColor {
    HudColor { r, g, b, a }
}

pub const fn full(r: f32, g: f32, b: f32) -> HudColor {
    color(r, g, b, 1.0)
}

pub const PLAIN: HudColor = full(1.0, 1.0, 1.0);
pub const NONE: HudColor = color(0.0, 0.0, 0.0, 0.0);

/// White with that opacity.
pub const fn white(a: f32) -> HudColor {
    color(1.0, 1.0, 1.0, a)
}

fn curve(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

impl HudColor {
    pub fn faded(self, by: f32) -> Self {
        Self {
            a: self.a * by,
            ..self
        }
    }

    pub fn packed(self) -> Color {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let of = |v: f32| c(curve(v.max(0.0)));
        rgba(of(self.r), of(self.g), of(self.b), c(self.a))
    }

    fn list(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

#[derive(Clone, Debug)]
pub struct HudImage {
    pub view: TextureView,
    /// The file holds numbers, not a picture: it is converted when drawn.
    pub linear: bool,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Regular,
    Medium,
    Bold,
    Light,
    Title,
}
pub const FACES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum HudSound {
    Countdown,
    RoundWon,
    RoundLost,
    ChatTick,
    MenuHover,
    MenuClick,
    SubtabHover,
    GunHover,
    GunSelect,
    SkinEquip,
    AgentHover,
    AgentChoose,
    ShopOpen,
    ShopClose,
    ShopHover,
    ShopBuy,
    ListOpen,
    PanelOpen,
    PanelClose,
    SkinTurned,
    MapEntered,
}
const SOUNDS: usize = HudSound::MapEntered as usize + 1;

/// All that is in the file. It can be read on another thread.
pub struct HudPack {
    images: HashMap<String, HudImage>,
    fonts: [Arc<[u8]>; FACES],
    heights: [f32; FACES],
    sounds: Vec<Arc<SoundEvent>>,
}

/// Height of a line for each unit of the letters: the game sizes the letters, `Fonts` the line.
fn line_height(font: &[u8]) -> Result<f32> {
    let at = |p: usize, bytes: usize| {
        (0..bytes).fold(0u32, |v, k| {
            v << 8 | u32::from(font.get(p + k).copied().unwrap_or(0))
        })
    };
    let (mut unit, mut up, mut down) = (0.0, 0.0, 0.0);
    for k in 0..at(4, 2) as usize {
        let entry = 12 + 16 * k;
        let table = at(entry + 8, 4) as usize;
        match at(entry, 4) {
            0x6865_6164 => unit = at(table + 18, 2) as f32,
            0x6868_6561 => {
                up = f32::from(at(table + 4, 2) as u16 as i16);
                down = f32::from(at(table + 6, 2) as u16 as i16);
            }
            _ => {}
        }
    }
    if unit <= 0.0 || up <= down {
        return Err("bad font".into());
    }
    Ok((up - down) / unit)
}

impl HudPack {
    pub const VERSION: &[u8; 4] = b"TRUl";

    pub fn read(device: &Device, queue: &Queue, file: &Path) -> Result<Self> {
        let bytes = std::fs::read(file).map_err(|_| "no file")?;
        let mut l = FileReader::new(&bytes);
        if l.bytes(4)? != Self::VERSION {
            return Err("bad file".into());
        }
        let mut images = HashMap::new();
        for _ in 0..l.count(24)? {
            let name = l.text()?;
            let linear = l.int()? != 0;
            let (format, w, h) = (l.int()?, l.int()?, l.int()?);
            if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
                return Err("bad drawing".into());
            }
            let mut t = Texture {
                format,
                // the colors are mixed as they are shown
                srgb: false,
                w: w as u32,
                h: h as u32,
                mips: Vec::new(),
            };
            for k in 0..l.count(4)? {
                let size = l.count(1)?;
                let m = l.bytes(size)?;
                let (w, h) = t.size(k);
                let (w, h) = (w as usize, h as usize);
                let least = match format {
                    61 => w * h,
                    87 => w * h * 4,
                    1 | 4 => w.div_ceil(4) * h.div_ceil(4) * 8,
                    _ => w.div_ceil(4) * h.div_ceil(4) * 16,
                };
                if size < least {
                    return Err("bad drawing".into());
                }
                t.mips.push(m.to_vec());
            }
            let view = gpu::picture(device, queue, &t).ok_or("bad drawing")?;
            let (w, h) = (w as f32, h as f32);
            images.insert(name, HudImage { view, linear, w, h });
        }
        let mut fonts: [Arc<[u8]>; FACES] = std::array::from_fn(|_| Arc::from([]));
        let mut heights = [0.0; FACES];
        for _ in 0..l.count(8)? {
            let name = l.text()?;
            let size = l.count(1)?;
            let data = l.bytes(size)?;
            let names = ["Regular", "Medium", "Bold", "Light", "Title"];
            if let Some(k) = names.iter().position(|n| *n == name) {
                heights[k] = line_height(data)?;
                fonts[k] = data.into();
            }
        }
        if fonts.iter().any(|f| f.is_empty()) {
            return Err("missing font".into());
        }
        let sounds: Vec<_> = read_events(&mut l)?.into_iter().map(Arc::new).collect();
        if sounds.len() != SOUNDS {
            return Err("missing sound".into());
        }
        Ok(Self {
            images,
            fonts,
            heights,
            sounds,
        })
    }
}

const FIRE: [&str; 4] = ["fire_flames", "fire_noise", "fire_smoke", "fire_shape"];

/// Draws in the units of the game.
pub struct HudArt {
    /// Everything goes here until somebody puts another one in its place.
    pub list: List,
    pack: Option<Arc<HudPack>>,
    fonts: [Font; FACES],
    heights: [f32; FACES],
    scale: f32,
    width: f32,
    screen: At,
}

impl HudArt {
    /// `text`: the font of everything until the file of the game is read.
    pub fn new(fonts: Rc<Fonts>, text: Font) -> Self {
        Self {
            list: List::new(fonts),
            pack: None,
            fonts: [text; FACES],
            heights: [1.2; FACES],
            scale: 1.0,
            width: 1920.0,
            screen: [1920.0, 1080.0],
        }
    }

    /// `symbols`: fonts with the letters that the game's lack, for the names of songs.
    pub fn take_pack(&mut self, pack: Arc<HudPack>, symbols: &[Arc<[u8]>]) {
        self.heights = pack.heights;
        for (k, file) in pack.fonts.iter().enumerate() {
            let mut files = vec![file.clone()];
            if k == Face::Regular as usize {
                files.extend_from_slice(symbols);
            }
            if let Some(f) = self.list.fonts.add(&files) {
                self.fonts[k] = f;
            }
        }
        self.pack = Some(pack);
    }

    /// Another one with the same fonts and drawings, and a list of its own.
    pub fn beside(&self) -> Self {
        Self {
            list: List::new(self.list.fonts.clone()),
            pack: self.pack.clone(),
            fonts: self.fonts,
            heights: self.heights,
            ..*self
        }
    }

    pub fn ready(&self) -> bool {
        self.pack.is_some()
    }

    pub fn sound(&self, which: HudSound) -> Option<&Arc<SoundEvent>> {
        self.pack.as_ref()?.sounds.get(which as usize)
    }

    pub fn find(&self, name: &str) -> Option<HudImage> {
        self.pack.as_ref()?.images.get(name).cloned()
    }

    pub fn begin(&mut self, screen: At) {
        self.screen = screen;
        self.scale = screen[1].max(1.0) / 1080.0;
        self.width = screen[0] / self.scale;
    }

    /// Pixels of a unit.
    pub fn unit(&self) -> f32 {
        self.scale
    }

    pub fn font(&self, face: Face) -> Font {
        self.fonts[face as usize]
    }

    /// In units, as the list sizes a font.
    pub fn letter_height(&self, face: Face, points: f32) -> f32 {
        points * 96.0 / 72.0 * self.heights[face as usize]
    }

    /// Of the screen, in units.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// How much was drawn; for `take`.
    pub fn drawn(&self) -> usize {
        self.list.corners.len()
    }

    /// Takes to another place what was drawn since `drawn` gave that number. `place`: from units to the screen, in pixels.
    pub fn take(&mut self, since: usize, place: impl Fn(At) -> At) {
        let s = self.scale;
        for c in &mut self.list.corners[since..] {
            c.at = place([c.at[0] / s, c.at[1] / s]);
        }
    }

    fn quad(
        &mut self,
        g: Option<&HudImage>,
        p: [At; 4],
        uv: (At, At),
        color: Color,
        m: Option<Material>,
        more: Option<&[TextureView; 3]>,
    ) {
        let Some(g) = g else { return };
        let numbers = Material {
            kind: if g.linear { 1.0 } else { 0.0 },
            ..Default::default()
        };
        self.list
            .picture(&g.view, p, uv, color, &m.unwrap_or(numbers), more);
    }

    fn corners(&self, at: At, size: At) -> [At; 4] {
        let s = self.scale;
        let (x0, y0) = (at[0] * s, at[1] * s);
        let (x1, y1) = ((at[0] + size[0]) * s, (at[1] + size[1]) * s);
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn with(
        &mut self,
        g: Option<&HudImage>,
        (at, size): (At, At),
        (mirrored, flipped): (bool, bool),
        color: Color,
        m: Option<Material>,
    ) {
        let p = self.corners(at, size);
        let (x, y) = (f32::from(u8::from(mirrored)), f32::from(u8::from(flipped)));
        self.quad(g, p, ([x, y], [1.0 - x, 1.0 - y]), color, m, None);
    }

    /// `turned`: mirrored and upside down.
    pub fn picture(
        &mut self,
        g: Option<&HudImage>,
        at: At,
        size: At,
        tint: HudColor,
        turned: (bool, bool),
    ) {
        self.with(g, (at, size), turned, tint.packed(), None);
    }

    pub fn image(&mut self, name: &str, at: At, size: At, tint: HudColor) {
        let g = self.find(name);
        self.picture(g.as_ref(), at, size, tint, (false, false));
    }

    pub fn mirrored(&mut self, name: &str, at: At, size: At, tint: HudColor, mirrored: bool) {
        let g = self.find(name);
        self.picture(g.as_ref(), at, size, tint, (mirrored, false));
    }

    /// On whole pixels, for what touches its neighbors.
    pub fn piece(&mut self, name: &str, at: At, size: At, tint: HudColor, mirrored: bool) {
        let whole = |v: f32| (v * self.scale).round() / self.scale;
        let a = at.map(whole);
        let b = [whole(at[0] + size[0]), whole(at[1] + size[1])];
        self.mirrored(name, a, [b[0] - a[0], b[1] - a[1]], tint, mirrored);
    }

    /// Fills the place without changing the shape of the picture, which is cut. `zoom`: over that.
    pub fn cover(&mut self, g: Option<&HudImage>, at: At, size: At, tint: HudColor, zoom: f32) {
        let Some(i) = g.filter(|i| i.h > 0.0 && size[1] > 0.0) else {
            return;
        };
        let (wide, own) = (size[0] / size[1], i.w / i.h);
        let u = (wide / own).min(1.0) / zoom / 2.0;
        let v = (own / wide).min(1.0) / zoom / 2.0;
        let p = self.corners(at, size);
        let uv = ([0.5 - u, 0.5 - v], [0.5 + u, 0.5 + v]);
        self.quad(g, p, uv, tint.packed(), None, None);
    }

    /// Turned around its middle.
    pub fn tilted(
        &mut self,
        g: Option<&HudImage>,
        middle: At,
        size: At,
        angle: f32,
        tint: HudColor,
    ) {
        let (s, c) = angle.sin_cos();
        let k = self.scale;
        let of = |x: f32, y: f32| {
            let (x, y) = (x * size[0] / 2.0, y * size[1] / 2.0);
            [
                (middle[0] + x * c - y * s) * k,
                (middle[1] + x * s + y * c) * k,
            ]
        };
        let p = [of(-1.0, -1.0), of(1.0, -1.0), of(1.0, 1.0), of(-1.0, 1.0)];
        self.quad(g, p, ([0.0; 2], [1.0; 2]), tint.packed(), None, None);
    }

    /// Only the left part of it.
    pub fn part(&mut self, name: &str, at: At, size: At, full: f32, tint: HudColor) {
        let full = full.clamp(0.0, 1.0);
        let g = self.find(name);
        let p = self.corners(at, [size[0] * full, size[1]]);
        let uv = ([0.0; 2], [full, 1.0]);
        self.quad(g.as_ref(), p, uv, tint.packed(), None, None);
    }

    /// Around the center of the screen: distance up, turned clockwise by angle.
    pub fn around(&mut self, name: &str, up: f32, size: At, angle: f32, tint: HudColor) {
        let (s, c) = angle.sin_cos();
        let (k, center) = (self.scale, self.width / 2.0);
        let of = |x: f32, y: f32| [(center + x * c - y * s) * k, (540.0 + x * s + y * c) * k];
        let (w, h) = (size[0] / 2.0, size[1] / 2.0);
        let p = [
            of(-w, -up - h),
            of(w, -up - h),
            of(w, -up + h),
            of(-w, -up + h),
        ];
        let g = self.find(name);
        let uv = ([0.0; 2], [1.0; 2]);
        self.quad(g.as_ref(), p, uv, tint.packed(), None, None);
    }

    /// One of the drawings of a picture that has columns x rows of them, as light over what is behind. `part`: of its time, from 0
    /// to 1.
    pub fn flipbook(
        &mut self,
        name: &str,
        (at, size): (At, At),
        tint: HudColor,
        (columns, rows): (i32, i32),
        part: f32,
    ) {
        if !(0.0..=1.0).contains(&part) {
            return;
        }
        let frame = (part.min(0.99) * (columns * rows) as f32) as i32;
        let (w, h) = (1.0 / columns as f32, 1.0 / rows as f32);
        let (u, v) = ((frame % columns) as f32 * w, (frame / columns) as f32 * h);
        let m = Material {
            kind: 9.0,
            a: [tint.r, tint.g, tint.b, 1.0],
            ..Default::default()
        };
        let g = self.find(name);
        let p = self.corners(at, size);
        let uv = ([u, v], [u + w, v + h]);
        self.quad(g.as_ref(), p, uv, WHITE, Some(m), None);
    }

    /// On whole pixels, so that neighbors neither leave a seam nor add up, and lines never vanish.
    pub fn rect(&mut self, at: At, size: At, tint: HudColor) {
        let s = self.scale;
        let a = at.map(|v| (v * s).round());
        let b = [0, 1].map(|k| ((at[k] + size[k]) * s).round().max(a[k] + 1.0));
        self.list.rect(a, b, tint.packed());
    }

    /// With soft edges, for what `take` will tilt.
    pub fn smooth(&mut self, at: At, size: At, tint: HudColor) {
        let p = self.corners(at, size);
        self.list.convex(&p, tint.packed(), false);
    }

    pub fn diamond(&mut self, c: At, r: f32, tint: HudColor, filled: bool) {
        let s = self.scale;
        let p = [
            [c[0] * s, (c[1] - r) * s],
            [(c[0] + r) * s, c[1] * s],
            [c[0] * s, (c[1] + r) * s],
            [(c[0] - r) * s, c[1] * s],
        ];
        if filled {
            self.list.convex(&p, tint.packed(), false);
        } else {
            self.list.outline(&p, tint.packed(), s);
        }
    }

    /// The sizes of the game are in points, of which there are 72 for every 96 units. `spacing`: added after each letter.
    pub fn measure(&self, face: Face, points: f32, text: &str, spacing: f32) -> At {
        let size = points * 96.0 / 72.0 * self.heights[face as usize];
        let wide = self
            .list
            .fonts
            .measure(self.font(face), size * self.scale, text);
        [
            wide[0] / self.scale + spacing * (text.len().max(1) - 1) as f32,
            size,
        ]
    }

    fn letters(&mut self, face: Face, size: f32, mut at: At, color: Color, text: &str, space: f32) {
        let font = self.font(face);
        // to the nearest pixel, which the list would cut to the previous one
        let whole = |at: At| at.map(f32::round);
        if space == 0.0 {
            return self.list.text(font, size, whole(at), color, text);
        }
        let mut letter = [0; 4];
        for c in text.chars() {
            let c = &*c.encode_utf8(&mut letter);
            self.list.text(font, size, whole(at), color, c);
            at[0] += self.list.fonts.measure(font, size, c)[0] + space * self.scale;
        }
    }

    /// The middle of what is seen of the letters.
    fn middle_of(&self, face: Face, points: f32, text: &str, spacing: f32) -> At {
        let size = self.measure(face, points, text, spacing);
        let of = |c: char| {
            let c = if c.is_ascii() { c } else { '0' };
            self.list
                .fonts
                .glyph(self.font(face), size[1] * self.scale, c)
        };
        let (digit, own) = of('0');
        let unit = size[1] / own;
        let first = of(text.chars().next().unwrap_or('0')).0;
        let last = of(text.chars().next_back().unwrap_or('0')).0;
        let left = first.min[0] * unit;
        let right = size[0] - (last.advance - last.max[0]) * unit;
        [
            (left + right) / 2.0,
            (digit.min[1] + digit.max[1]) / 2.0 * unit,
        ]
    }

    /// By what is seen of the letters, not by the space the font keeps around them; the height is the one of the digits.
    pub fn centered(&mut self, face: Face, points: f32, at: At, text: &str, color: HudColor) {
        self.centered_with(face, points, at, text, color, NONE, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn centered_with(
        &mut self,
        face: Face,
        points: f32,
        at: At,
        text: &str,
        color: HudColor,
        edge: HudColor,
        spacing: f32,
    ) {
        if text.is_empty() {
            return;
        }
        let m = self.middle_of(face, points, text, spacing);
        let at = [at[0] - m[0], at[1] - m[1]];
        self.text_with(face, points, at, text, color, edge, 1.0, spacing);
    }

    /// A word with pieces missing, which move with time (UI_Onfire), around its center, grown from it. One pattern covers the whole
    /// word, from the start of the first letter to the end of the last, as tall as the line and a bit higher.
    pub fn cut_letters(
        &mut self,
        face: Face,
        points: f32,
        at: At,
        text: &str,
        color: HudColor,
        time: f32,
    ) {
        if text.is_empty() {
            return;
        }
        let tall = points * 96.0 / 72.0 * self.heights[face as usize] * self.scale;
        let m = self.middle_of(face, points, text, 0.0);
        let left = (at[0] - m[0]) * self.scale;
        let y = (at[1] - m[1]) * self.scale;
        let wide = self.measure(face, points, text, 0.0)[0] * self.scale;
        let fonts = self.list.fonts.clone();
        let mut x = left;
        for c in text.bytes() {
            let c = if c.is_ascii() { c as char } else { '0' };
            let (g, _) = fonts.glyph(self.font(face), tall, c);
            if g.visible {
                // from the picture of the letters to the word
                let (a, b) = (g.uv_min, g.uv_max);
                let k = [
                    (g.max[0] - g.min[0]) / (b[0] - a[0]) / wide,
                    (g.max[1] - g.min[1]) / (b[1] - a[1]) / tall,
                ];
                let m = Material {
                    kind: 7.0,
                    time,
                    a: [
                        k[0],
                        k[1],
                        (x + g.min[0] - left) / wide - a[0] * k[0],
                        g.min[1] / tall - a[1] * k[1] + 0.04,
                    ],
                    ..Default::default()
                };
                let min = [x + g.min[0], y + g.min[1]];
                let max = [x + g.max[0], y + g.max[1]];
                self.list.letter(min, max, (a, b), color.packed(), &m);
            }
            x += g.advance;
        }
    }

    pub fn text(&mut self, face: Face, points: f32, at: At, text: &str, color: HudColor) {
        self.text_with(face, points, at, text, color, NONE, 1.0, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_with(
        &mut self,
        face: Face,
        points: f32,
        at: At,
        text: &str,
        color: HudColor,
        edge: HudColor,
        spread: f32,
        spacing: f32,
    ) {
        if text.is_empty() {
            return;
        }
        let s = self.scale;
        let size = points * 96.0 / 72.0 * self.heights[face as usize] * s;
        if edge.a > 0.0 {
            for k in 0..8 {
                let (a, d) = (k as f32 * std::f32::consts::FRAC_PI_4, spread * s);
                let at = [at[0] * s + a.cos() * d, at[1] * s + a.sin() * d];
                self.letters(face, size, at, edge.faded(0.3).packed(), text, spacing);
            }
        }
        let at = [at[0] * s, at[1] * s];
        self.letters(face, size, at, color.packed(), text, spacing);
    }

    pub fn portrait(
        &mut self,
        face: Option<&HudImage>,
        place: (At, At),
        back: HudColor,
        alpha: f32,
        mirrored: bool,
    ) {
        let m = Material {
            kind: 2.0,
            a: back.list(),
            ..Default::default()
        };
        self.with(
            face,
            place,
            (mirrored, false),
            white(alpha).packed(),
            Some(m),
        );
    }

    pub fn shield(
        &mut self,
        place: (At, At),
        full: f32,
        fill: HudColor,
        stroke: HudColor,
        alpha: f32,
    ) {
        let m = Material {
            kind: 3.0,
            full,
            a: fill.list(),
            b: stroke.list(),
            ..Default::default()
        };
        let g = self.find("shield");
        let tint = white(alpha).packed();
        self.with(g.as_ref(), place, (false, false), tint, Some(m));
    }

    pub fn flames(
        &mut self,
        (at, size): (At, At),
        team: HudColor,
        time: f32,
        strength: f32,
        alpha: f32,
        mirrored: bool,
    ) {
        let [Some(g), Some(a), Some(b), Some(c)] = FIRE.map(|n| self.find(n)) else {
            return;
        };
        let m = Material {
            kind: 4.0,
            full: strength,
            time,
            a: team.list(),
            ..Default::default()
        };
        let x = f32::from(u8::from(mirrored));
        let uv = ([x, 0.0], [1.0 - x, 1.0]);
        let p = self.corners(at, size);
        let more = [a.view, b.view, c.view];
        let tint = white(alpha).packed();
        self.quad(Some(&g), p, uv, tint, Some(m), Some(&more));
    }

    /// Of the lines of the list of kills.
    pub fn gradient(&mut self, at: At, size: At, tint: HudColor, mirrored: bool) {
        let m = Material {
            kind: 5.0,
            ..Default::default()
        };
        let g = self.find("feed_line");
        self.with(
            g.as_ref(),
            (at, size),
            (mirrored, false),
            tint.packed(),
            Some(m),
        );
    }

    /// Behind who has the ultimate: UI_ULTReady. Upside down, as the game puts them there.
    pub fn sparks(&mut self, at: At, size: At, tint: HudColor, time: f32) {
        let m = Material {
            kind: 8.0,
            full: 1.131_137,
            time,
            ..Default::default()
        };
        let g = self.find("key");
        self.with(
            g.as_ref(),
            (at, size),
            (false, true),
            tint.packed(),
            Some(m),
        );
    }

    /// What is behind it, out of focus. `strength`: as the game writes it, in units.
    pub fn blur(&mut self, at: At, size: At, strength: f32, alpha: f32) {
        let m = Material {
            kind: 6.0,
            full: strength * self.scale * 0.4,
            a: [self.screen[0], self.screen[1], 0.0, 0.0],
            ..Default::default()
        };
        let g = self.find("key");
        let tint = white(alpha).packed();
        self.with(g.as_ref(), (at, size), (false, false), tint, Some(m));
    }

    /// Three pieces side by side: the two ends as tall as they are drawn, and the middle stretched.
    pub fn stretched(&mut self, name: &str, at: At, size: At, tint: HudColor) {
        let end = size[0].min(size[1]) / 2.0;
        let x = [at[0], at[0] + end, at[0] + size[0] - end, at[0] + size[0]];
        let u = [0.0, 0.5, 0.5, 1.0];
        let (y0, y1) = (at[1] * self.scale, (at[1] + size[1]) * self.scale);
        let g = self.find(name);
        for k in 0..3 {
            let (x0, x1) = ((x[k] * self.scale).round(), (x[k + 1] * self.scale).round());
            if x1 > x0 {
                let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                let uv = ([u[k], 0.0], [u[k + 1], 1.0]);
                self.quad(g.as_ref(), p, uv, tint.packed(), None, None);
            }
        }
    }
}

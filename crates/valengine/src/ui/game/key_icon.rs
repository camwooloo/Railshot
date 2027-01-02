//! Keys and the mouse, as caps of bone with letters of ink.
use super::art::{Face, HudArt, HudColor};
use super::shapes::{BONE, INK, ORANGE};
use crate::settings::keys::{WHEEL_DOWN, WHEEL_UP, key_name};
use crate::ui::list::At;

pub const HEIGHT: f32 = 32.0;
const POINTS: f32 = 13.0;
const SIDES: f32 = 9.0;

/// The part of the mouse that is lit; none for a key.
fn mouse_part(key: i32) -> Option<&'static str> {
    match key {
        1 => Some("mouse_left"),
        2 => Some("mouse_right"),
        4 | WHEEL_UP | WHEEL_DOWN => Some("mouse_wheel"),
        _ => None,
    }
}

/// If it is drawn as a mouse, and not written.
pub fn is_mouse(key: i32) -> bool {
    mouse_part(key).is_some()
}

/// Short, as on the key itself.
fn label(key: i32) -> String {
    let short = match key {
        0x1B => "ESC",
        0x20 => "SPACE",
        0xA0 | 0xA1 => "SHIFT",
        0xA2 | 0xA3 => "CTRL",
        0xA4 | 0xA5 => "ALT",
        5 => "M4",
        6 => "M5",
        _ => return key_name(key).to_ascii_uppercase(),
    };
    short.into()
}

pub fn width(art: &HudArt, key: i32) -> f32 {
    if is_mouse(key) {
        return HEIGHT;
    }
    let wide = art.measure(Face::Bold, POINTS, &label(key), 0.0)[0];
    (wide.ceil() + 2.0 * SIDES).max(HEIGHT)
}

fn mouse(art: &mut HudArt, part: &str, at: At, side: f32, tint: HudColor) {
    // the picture of the mouse leaves a wide border around it
    let grown = side * 0.16;
    let from = [at[0] - grown, at[1] - grown];
    let size = [side + 2.0 * grown; 2];
    art.image("mouse", from, size, tint);
    art.image(part, from, size, ORANGE.faded(tint.a));
}

/// A round one, for the prompts in the world. `k`: times its size.
pub fn boxed(art: &mut HudArt, key: i32, at: At, k: f32) {
    let side = HEIGHT * k;
    if let Some(part) = mouse_part(key) {
        return mouse(art, part, at, side, BONE);
    }
    art.soft_panel(at, [side, side], side / 2.0, ORANGE);
    let letters = label(key);
    let wide = art.measure(Face::Bold, POINTS * k, &letters, 0.0)[0];
    let points = POINTS * k * (20.0 * k / wide.max(1.0)).min(1.0);
    let middle = [at[0] + side / 2.0, at[1] + side / 2.0];
    art.centered(Face::Bold, points, middle, &letters, INK);
}

/// `at`: its top left corner.
pub fn draw(art: &mut HudArt, key: i32, at: At, alpha: f32) {
    if let Some(part) = mouse_part(key) {
        return mouse(art, part, at, HEIGHT, BONE.faded(alpha));
    }
    let w = width(art, key);
    art.panel(at, [w, HEIGHT], 9.0, BONE.faded(alpha));
    let middle = [at[0] + w / 2.0, at[1] + HEIGHT / 2.0];
    art.centered(Face::Bold, POINTS, middle, &label(key), INK.faded(alpha));
}

/// Around its middle, as small as the letters beside it.
pub fn small(art: &mut HudArt, key: i32, c: At, tint: HudColor) {
    if let Some(part) = mouse_part(key) {
        return mouse(art, part, [c[0] - 11.0, c[1] - 11.0], 22.0, tint);
    }
    art.centered(Face::Bold, 11.0, c, &label(key), tint);
}

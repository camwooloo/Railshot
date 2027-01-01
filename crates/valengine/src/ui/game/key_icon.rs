//! The icons of keys and of the mouse of the game (Shared_Keyboard_Prompt and Shared_Mouse_Prompt, in the white look of the replays).
use super::art::{Face, HudArt, HudColor, PLAIN, full, white};
use crate::settings::keys::{WHEEL_DOWN, WHEEL_UP, key_name};
use crate::ui::list::At;

pub const HEIGHT: f32 = 32.0;
const LETTERS: HudColor = full(0.0573, 0.0573, 0.0573);
const PRESSED: HudColor = full(0.0976, 0.7231, 0.552);
const POINTS: f32 = 15.0;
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
    let wide = art.measure(Face::Medium, POINTS, &label(key), 0.0)[0];
    (wide.ceil() + 2.0 * SIDES).max(HEIGHT)
}

/// The one of the prompts in the world (KeyboardKeyBTN), as wide as tall. `k`: times its size.
pub fn boxed(art: &mut HudArt, key: i32, at: At, k: f32) {
    const KEY: f32 = 14.0;
    const ROOM: f32 = 5.0;
    let side = HEIGHT * k;
    art.smooth(at, [side, side], white(0.2));
    art.smooth(at, [side, k], PLAIN);
    art.smooth([at[0], at[1] + side - k], [side, k], PLAIN);
    art.smooth([at[0], at[1] + k], [k, side - 2.0 * k], PLAIN);
    art.smooth([at[0] + side - k, at[1] + k], [k, side - 2.0 * k], PLAIN);
    if let Some(part) = mouse_part(key) {
        art.image("mouse", at, [side, side], PLAIN);
        art.image(part, at, [side, side], PRESSED);
        return;
    }
    let letters = label(key);
    let wide = art.measure(Face::Medium, KEY * k, &letters, 0.0)[0];
    let points = KEY * k * ((HEIGHT - 2.0 * ROOM) * k / wide.max(1.0)).min(1.0);
    let middle = [at[0] + side / 2.0, at[1] + side / 2.0];
    art.centered(Face::Medium, points, middle, &letters, PLAIN);
}

/// `at`: its top left corner.
pub fn draw(art: &mut HudArt, key: i32, at: At, alpha: f32) {
    if let Some(part) = mouse_part(key) {
        // the picture of the mouse leaves a wide border around it
        const GROWN: f32 = 5.0;
        let from = [at[0] - GROWN, at[1] - GROWN];
        let size = [HEIGHT + 2.0 * GROWN; 2];
        art.image("mouse", from, size, white(alpha));
        art.image(part, from, size, PRESSED.faded(alpha));
        return;
    }
    let w = width(art, key);
    art.stretched("key", at, [w, HEIGHT], white(alpha));
    let middle = [at[0] + w / 2.0, at[1] + HEIGHT / 2.0];
    art.centered(
        Face::Medium,
        POINTS,
        middle,
        &label(key),
        LETTERS.faded(alpha),
    );
}

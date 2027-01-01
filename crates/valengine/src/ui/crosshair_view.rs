//! Draws the crosshairs.
use super::crosshair::{CrosshairLayer, ScopeCrosshair, strokes};
use super::list::{At, Color, List, rgba};

fn color(rgb: u32, opacity: f32) -> Color {
    let [b, g, r, _] = rgb.to_le_bytes();
    rgba(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// How far each error opens the crosshair, in pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opens {
    pub shot: f32,
    pub movement: f32,
    pub minimum: f32,
}

/// Around a point. `top`: opacity of the upper line. `round`: a circle in the place of the inner lines.
pub fn draw_crosshair(
    to: &mut List,
    m: &CrosshairLayer,
    c: At,
    opens: Opens,
    top: f32,
    round: bool,
) {
    let g = m.outline_thickness;
    let edge = color(0, m.outline_opacity);
    let own = m.final_color();
    let mut only = m.clone();
    if round {
        only.inside.shows = false;
        only.outside.shows = false;
        let r = (opens.shot + opens.movement).max(2.0);
        let e = m.inside.thickness.max(1.0);
        if m.outline {
            to.circle(c, r + e / 2.0 + g / 2.0, edge, 96, g);
            if r - e / 2.0 - g / 2.0 > 1.0 {
                to.circle(c, r - e / 2.0 - g / 2.0, edge, 96, g);
            }
        }
        to.circle(c, r, color(own, m.inside.opacity), 96, e);
    }
    let all = strokes(
        &only,
        c[0],
        c[1],
        opens.shot,
        opens.movement,
        opens.minimum,
        top,
    );
    if m.outline {
        for t in &all {
            // borders first: one stroke's border does not cover its neighbor
            let b = if t.top {
                color(0, m.outline_opacity * top)
            } else {
                edge
            };
            to.rect([t.x0 - g, t.y0 - g], [t.x1 + g, t.y0], b);
            to.rect([t.x0 - g, t.y1], [t.x1 + g, t.y1 + g], b);
            to.rect([t.x0 - g, t.y0], [t.x0, t.y1], b);
            to.rect([t.x1, t.y0], [t.x1 + g, t.y1], b);
        }
    }
    for t in &all {
        to.rect([t.x0, t.y0], [t.x1, t.y1], color(own, t.opacity));
    }
}

/// The dot of the sniper scope. `height`: of the screen, in pixels.
pub fn draw_scope_dot(to: &mut List, scope: &ScopeCrosshair, center: At, height: f32) {
    let [b, g, r, _] = scope.final_color().to_le_bytes();
    let c = rgba(r, g, b, (scope.opacity * 255.0) as u8);
    to.disc(center, 2.75 * scope.size * height / 1080.0, c, 32);
}

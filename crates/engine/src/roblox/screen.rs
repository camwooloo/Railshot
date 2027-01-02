//! Paints what a Roblox game shows on its screen: boxes with round corners and words, as `world/screen.luau` has laid them out.

use super::run::{Kind, Paint};
use egui::{
    Align, Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind, pos2, text::LayoutJob,
    vec2,
};

fn color(c: [f32; 4]) -> Color32 {
    let n = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(n(c[0]), n(c[1]), n(c[2]), n(c[3]))
}

pub fn paint(p: &Painter, screen: Rect, all: &[Paint]) {
    let rect = |r: [f32; 4]| Rect::from_min_size(screen.min + vec2(r[0], r[1]), vec2(r[2], r[3]));
    for a in all {
        let at = rect(a.rect);
        let p = match a.clip {
            Some([x0, y0, x1, y1]) => p.with_clip_rect(
                Rect::from_min_max(screen.min + vec2(x0, y0), screen.min + vec2(x1, y1))
                    .intersect(p.clip_rect()),
            ),
            None => p.clone(),
        };
        match &a.kind {
            Kind::Box { round } => {
                let round = CornerRadius::same(
                    round
                        .min(at.width().min(at.height()) * 0.5)
                        .clamp(0.0, 255.0) as u8,
                );
                if a.color[3] > 0.0 {
                    p.rect_filled(at, round, color(a.color));
                }
                if let Some((c, thick)) = a.edge {
                    p.rect_stroke(at, round, Stroke::new(thick, color(c)), StrokeKind::Outside);
                }
            }
            Kind::Words {
                text,
                size,
                fits,
                most,
                wraps,
                across,
                down,
                bold,
            } => {
                let lay = |size: f32| {
                    let mut job = LayoutJob::simple(
                        text.clone(),
                        FontId::proportional(size),
                        color(a.color),
                        if *wraps || *fits {
                            at.width().max(1.0)
                        } else {
                            f32::INFINITY
                        },
                    );
                    job.halign = if *across < 0.25 {
                        Align::LEFT
                    } else if *across > 0.75 {
                        Align::RIGHT
                    } else {
                        Align::Center
                    };
                    p.layout_job(job)
                };
                let mut g = lay(if *fits {
                    at.height().min(most.unwrap_or(100.0)).max(1.0)
                } else {
                    *size
                });
                if *fits {
                    // The largest size at which all of it has room, without breaking a word.
                    let longest = text.split_whitespace().map(str::len).max().unwrap_or(1) as f32;
                    let mut size = at
                        .height()
                        .min(most.unwrap_or(100.0))
                        .min(at.width() / longest.max(1.0) * 1.9);
                    for _ in 0..24 {
                        g = lay(size.max(1.0));
                        if g.size().y <= at.height() + 1.0 && g.size().x <= at.width() + 1.0
                            || size <= 4.0
                        {
                            break;
                        }
                        size *= 0.9;
                    }
                }
                let to = pos2(
                    at.left() + at.width() * across,
                    at.top() + (at.height() - g.size().y) * down,
                );
                if let Some((c, _)) = a.edge {
                    for d in [
                        vec2(-1.0, 0.0),
                        vec2(1.0, 0.0),
                        vec2(0.0, -1.0),
                        vec2(0.0, 1.0),
                    ] {
                        p.galley_with_override_text_color(to + d, g.clone(), color(c));
                    }
                }
                if *bold {
                    p.galley(to + vec2(0.5, 0.0), g.clone(), Color32::WHITE);
                }
                p.galley(to, g, Color32::WHITE);
            }
        }
    }
}

//! The parts that every editor page is made of: sliders, fields, switches, lists, the colour picker and cards.
//! All of them take the colours of the program, light or dark.

use crate::scene::Rgb;
use egui::{
    Align2, Color32, CursorIcon, Id, Key, Mesh, Painter, Popup, PopupCloseBehavior, Pos2, Rect,
    Response, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
pub use railshot_front::look::{self, EMBER, HOT, Kind, ORANGE, Palette, icon, round, tap};

pub const RED: Color32 = Color32::from_rgb(0xf0, 0x4a, 0x4a);
pub const LEAF: Color32 = Color32::from_rgb(0x35, 0xb2, 0x5f);
pub const BLUE: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xf5);
/// X, Y and Z.
pub const AXES: [Color32; 3] = [RED, LEAF, BLUE];
/// The height of one line in a panel.
pub const LINE: f32 = 36.0;
pub const CORNER: f32 = 12.0;

/// Orange that can be read on a panel of this colour.
pub fn warm(c: &Palette) -> Color32 {
    if c.dark {
        HOT
    } else {
        Color32::from_rgb(0xd0, 0x36, 0x04)
    }
}

/// Set up what egui draws by itself, so that nothing looks out of place.
pub fn calm_style(ui: &mut Ui) {
    let s = ui.spacing_mut();
    s.item_spacing = vec2(8.0, 6.0);
    s.interact_size.y = LINE;
}

/// A floating panel. Presses on it don't go through to what lies below.
pub fn float(ui: &Ui, c: &Palette, r: Rect, corner: f32) -> Painter {
    ui.interact(
        r,
        ui.scope_id()
            .with(("float", r.min.x as i32, r.min.y as i32)),
        Sense::click_and_drag(),
    );
    let p = ui.painter().clone();
    look::shadow(&p, c, r, corner, 14, 44, 0.16);
    p.rect_filled(r, round(corner), c.panel);
    p
}

/// A panel with a column of widgets in it that can be scrolled.
pub fn column(ui: &mut Ui, name: &str, r: Rect, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).id_salt(name), |ui| {
        ui.set_clip_rect(r.expand2(vec2(8.0, 0.0)).intersect(ui.clip_rect()));
        calm_style(ui);
        ScrollArea::vertical()
            .id_salt(name)
            .auto_shrink(false)
            .show(ui, |ui| {
                // The scroll bar has its own place at the side.
                ui.set_width(r.width() - 4.0);
                add(ui);
                ui.add_space(12.0);
            });
    });
}

fn line(ui: &mut Ui, height: f32, sense: Sense) -> (Rect, Response) {
    ui.allocate_exact_size(vec2(ui.available_width(), height), sense)
}

pub fn title(ui: &mut Ui, c: &Palette, words: &str) {
    let (r, _) = line(ui, 26.0, Sense::hover());
    look::text(
        ui.painter(),
        pos2(r.left() + 2.0, r.center().y),
        Align2::LEFT_CENTER,
        words,
        17.0,
        600.0,
        c.ink,
    );
}

pub fn about(ui: &mut Ui, c: &Palette, words: &str) {
    let g = look::galley(
        ui.painter(),
        words,
        13.5,
        400.0,
        c.muted,
        ui.available_width() - 4.0,
    );
    let (r, _) = line(ui, g.size().y + 4.0, Sense::hover());
    ui.painter().galley(r.min + vec2(2.0, 2.0), g, c.muted);
}

/// A small name over the things that follow.
pub fn label(ui: &mut Ui, c: &Palette, words: &str) {
    let (r, _) = line(ui, 20.0, Sense::hover());
    look::text(
        ui.painter(),
        pos2(r.left() + 2.0, r.bottom() - 2.0),
        Align2::LEFT_BOTTOM,
        words,
        13.0,
        450.0,
        c.muted,
    );
}

/// A part of a panel that folds away.
pub fn section(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    path: &str,
    open: bool,
    add: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(("section", name));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    ui.add_space(4.0);
    let (r, _) = line(ui, 38.0, Sense::hover());
    let a = tap(ui, name, r);
    if a.clicked() {
        state.toggle(ui);
    }
    let (p, t) = (ui.painter(), state.openness(ui.ctx()));
    p.rect_filled(r, round(CORNER), c.fill.gamma_multiply(look::lit(ui, &a)));
    look::icon(
        p,
        path,
        pos2(r.left() + 16.0, r.center().y),
        18.0,
        1.8,
        if t > 0.5 { ORANGE } else { c.ink },
    );
    look::text(
        p,
        pos2(r.left() + 34.0, r.center().y),
        Align2::LEFT_CENTER,
        name,
        15.0,
        600.0,
        c.ink,
    );
    let at = pos2(r.right() - 16.0, r.center().y);
    let turn =
        |v: Vec2| at + egui::emath::Rot2::from_angle((t - 1.0) * std::f32::consts::FRAC_PI_2) * v;
    p.add(egui::Shape::line(
        vec![
            turn(vec2(-4.0, -2.0)),
            turn(vec2(0.0, 2.5)),
            turn(vec2(4.0, -2.0)),
        ],
        Stroke::new(1.8, c.muted),
    ));
    look::focus(p, &a, r, CORNER);
    state.show_body_unindented(ui, add);
    state.store(ui.ctx());
}

pub fn gap_line(ui: &mut Ui, c: &Palette) {
    let (r, _) = line(ui, 14.0, Sense::hover());
    ui.painter().hline(
        r.x_range().shrink(2.0),
        r.center().y,
        Stroke::new(1.0, c.dots.gamma_multiply(0.6)),
    );
}

/// A number as people write it.
pub fn plain(v: f32, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.')
    } else {
        &t
    };
    if t == "-0" { "0".into() } else { t.into() }
}

fn digits_for(span: f32) -> usize {
    if span >= 300.0 {
        0
    } else if span >= 20.0 {
        1
    } else {
        2
    }
}

#[derive(Clone, Default)]
struct Typing(String);

/// Type a number into this place. True while somebody does, and the number once they are done.
fn typing(ui: &mut Ui, c: &Palette, id: Id, r: Rect) -> (bool, Option<f32>) {
    let Some(mut t) = ui.data(|d| d.get_temp::<Typing>(id)) else {
        return (false, None);
    };
    ui.painter().rect_filled(r, round(CORNER), c.panel);
    ui.painter().rect_stroke(
        r,
        round(CORNER),
        Stroke::new(2.0, ORANGE),
        StrokeKind::Inside,
    );
    let ink = c.ink;
    let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| {
        ui.painter()
            .layout_job(look::job(t.as_str(), 14.0, 500.0, ink, f32::INFINITY))
    };
    let field = Rect::from_center_size(r.center(), vec2(r.width() - 16.0, 18.0));
    let edit = egui::TextEdit::singleline(&mut t.0)
        .id(id.with("field"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::CENTER_CENTER)
        .desired_width(field.width())
        .layouter(&mut lay);
    let a = ui.put(field, edit);
    if !a.has_focus() && !a.lost_focus() {
        a.request_focus();
    }
    if a.lost_focus() {
        ui.data_mut(|d| d.remove::<Typing>(id));
        let done = !ui.input(|i| i.key_pressed(Key::Escape));
        return (true, sum(&t.0).filter(|_| done));
    }
    ui.data_mut(|d| d.insert_temp(id, t));
    (true, None)
}

/// Numbers can be sums, such as 3*0.25.
fn sum(text: &str) -> Option<f32> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let text = text.trim_end_matches(|c: char| c.is_alphabetic() || matches!(c, '°' | '/' | '%'));
    fn part(t: &str) -> Option<f32> {
        if let Ok(v) = t.parse::<f32>() {
            return Some(v).filter(|v| v.is_finite());
        }
        // The last of the weakest signs is the outermost one. One at the very start belongs to a number.
        for signs in [['+', '-'], ['*', '/']] {
            let at = t
                .char_indices()
                .skip(1)
                .filter(|(i, c)| {
                    signs.contains(c)
                        && !matches!(t.as_bytes()[i - 1], b'*' | b'/' | b'+' | b'-' | b'e')
                })
                .last();
            if let Some((i, c)) = at {
                let (a, b) = (part(&t[..i])?, part(&t[i + 1..])?);
                return Some(match c {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    _ => a / b,
                })
                .filter(|v| v.is_finite());
            }
        }
        None
    }
    part(text)
}

/// A bar that fills up from the left. Drag it, double-click to type, right-click for the usual value.
pub fn slider(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    v: &mut f32,
    range: (f32, f32),
    unit: &str,
    usual: Option<f32>,
) -> bool {
    slider_to(ui, c, name, hint, v, range, range, unit, usual)
}
/// The same for something that is rarely very large: the bar ends early, and more can be typed.
#[allow(clippy::too_many_arguments)]
pub fn slider_to(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    v: &mut f32,
    (low, high): (f32, f32),
    all: (f32, f32),
    unit: &str,
    usual: Option<f32>,
) -> bool {
    let (r, a) = line(ui, LINE, Sense::click_and_drag());
    let id = a.id;
    let (busy, typed) = typing(ui, c, id, r);
    let old = *v;
    if let Some(t) = typed {
        *v = t.clamp(all.0, all.1);
    }
    if busy {
        return *v != old;
    }
    let inner = r.shrink2(vec2(3.0, 0.0));
    if a.dragged() || a.is_pointer_button_down_on() && a.drag_started() {
        // Slowly with Shift, for fine work.
        let fine = ui.input(|i| i.modifiers.shift);
        let d = a.drag_delta().x / inner.width() * (high - low) * if fine { 0.15 } else { 1.0 };
        // What the mouse has done is kept apart, or rounding would swallow small steps.
        // Asked before, because `data_mut` holds the lock that these need.
        let (begins, by) = (a.drag_started(), d);
        let raw = ui.data_mut(|m| {
            let raw = m.get_temp_mut_or(id.with("raw"), *v);
            if begins {
                *raw = *v;
            }
            *raw += by;
            *raw
        });
        let step = 10f32.powi(-(digits_for(high - low) as i32));
        *v = ((raw / step).round() * step).clamp(low, high);
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else if a.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if a.double_clicked() {
        ui.data_mut(|d| d.insert_temp(id, Typing(plain(*v, 3))));
    }
    if a.secondary_clicked()
        && let Some(u) = usual
    {
        *v = u;
    }
    let step = (high - low) / 50.0;
    if a.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        let by = ui.input(|i| {
            i.num_presses(Key::ArrowRight) as f32 - i.num_presses(Key::ArrowLeft) as f32
        });
        *v = (*v + by * step).clamp(low, high);
    }
    let words = format!("{}{unit}", plain(*v, digits_for(high - low)));
    a.widget_info(|| egui::WidgetInfo::slider(true, *v as f64, name));
    let p = ui.painter_at(r.expand(4.0));
    let lit = ui
        .ctx()
        .animate_bool_with_time(id.with("lit"), a.hovered() || a.dragged(), 0.12);
    p.rect_filled(r, round(CORNER), look::hover(c, c.fill, lit));
    let part = ((*v - low) / (high - low)).clamp(0.0, 1.0);
    let x = r.left() + part * r.width();
    if part > 0.0 {
        let fill = Rect::from_min_max(r.min, pos2(x, r.bottom()));
        let tone = ORANGE.gamma_multiply(if c.dark { 0.34 } else { 0.2 } + 0.1 * lit);
        // Cut from the whole shape, so that its round end stays round.
        p.with_clip_rect(fill.intersect(p.clip_rect()))
            .rect_filled(r, round(CORNER), tone);
    }
    let grip = pos2(x.clamp(r.left() + 5.0, r.right() - 5.0), r.center().y);
    if let Some(u) = usual.filter(|u| (*u - *v).abs() > (high - low) * 0.004) {
        let x = r.left() + ((u - low) / (high - low)).clamp(0.02, 0.98) * r.width();
        p.circle_filled(pos2(x, r.bottom() - 4.0), 1.5, c.muted.gamma_multiply(0.7));
    }
    let value = look::text(
        &p,
        pos2(r.right() - 13.0, r.center().y),
        Align2::RIGHT_CENTER,
        &words,
        14.0,
        600.0,
        c.ink,
    );
    let words = look::short(
        &p,
        pos2(r.left() + 13.0, r.center().y),
        name,
        14.0,
        450.0,
        c.ink,
        value.left() - r.left() - 22.0,
    );
    // Below the words, where it would cross them.
    let near = |t: Rect| (t.left() - 4.0..t.right() + 4.0).contains(&grip.x);
    let grip = if near(words) || near(value) {
        Rect::from_center_size(pos2(grip.x, r.bottom() - 4.5), vec2(3.0, 5.0))
    } else {
        Rect::from_center_size(grip, vec2(3.0, 14.0 + 6.0 * lit))
    };
    p.rect_filled(grip, round(1.5), ORANGE);
    look::focus(&p, &a, r.shrink(3.0), CORNER - 3.0);
    if !hint.is_empty() {
        a.on_hover_ui(|ui| tip(ui, c, hint));
    }
    *v != old
}

/// The words that come up beside the mouse.
pub fn tip(ui: &mut Ui, c: &Palette, words: &str) {
    ui.set_max_width(300.0);
    ui.label(look::job(words, 13.5, 400.0, c.ink, 300.0));
}

/// A number to drag or to type.
pub fn number(
    ui: &mut Ui,
    c: &Palette,
    r: Rect,
    name: &str,
    v: &mut f32,
    speed: f32,
    (low, high): (f32, f32),
    unit: &str,
    letter: Option<(&str, Color32)>,
) -> bool {
    let id = ui.scope_id().with(("number", name));
    let a = ui.interact(r, id, Sense::click_and_drag());
    let old = *v;
    let (busy, typed) = typing(ui, c, id, r);
    if let Some(t) = typed {
        *v = t.clamp(low, high);
    }
    if busy {
        return *v != old;
    }
    if a.hovered() || a.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if a.dragged() {
        let k = ui.input(|i| {
            if i.modifiers.shift {
                0.1
            } else if i.modifiers.command {
                10.0
            } else {
                1.0
            }
        });
        // Asked before, because `data_mut` holds the lock that these need.
        let (begins, by) = (a.drag_started(), a.drag_delta().x * speed * k);
        let raw = ui.data_mut(|m| {
            let raw = m.get_temp_mut_or(id.with("raw"), *v);
            if begins {
                *raw = *v;
            }
            *raw += by;
            *raw
        });
        let step = if speed * k >= 0.5 { 1.0 } else { 0.01 };
        *v = ((raw / step).round() * step).clamp(low, high);
    }
    if a.clicked() {
        ui.data_mut(|d| d.insert_temp(id, Typing(plain(*v, 3))));
    }
    a.widget_info(|| egui::WidgetInfo::drag_value(true, *v as f64));
    let (p, lit) = (
        ui.painter(),
        ui.ctx()
            .animate_bool_with_time(id.with("lit"), a.hovered() || a.dragged(), 0.12),
    );
    p.rect_filled(r, round(CORNER), look::hover(c, c.fill, lit));
    let mut left = r.left() + 8.0;
    if let Some((l, color)) = letter {
        p.rect_filled(
            Rect::from_min_size(pos2(r.left() + 7.0, r.center().y - 7.0), vec2(3.0, 14.0)),
            round(1.5),
            color,
        );
        look::text(
            p,
            pos2(r.left() + 15.0, r.center().y),
            Align2::LEFT_CENTER,
            l,
            12.0,
            600.0,
            c.muted,
        );
        left += 18.0;
    }
    let at = Rect::from_min_max(pos2(left, r.top()), r.max);
    look::text(
        &p.with_clip_rect(at),
        pos2(r.right() - 10.0, r.center().y),
        Align2::RIGHT_CENTER,
        &format!("{}{unit}", plain(*v, 2)),
        14.0,
        550.0,
        c.ink,
    );
    look::focus(p, &a, r.shrink(3.0), CORNER - 3.0);
    *v != old
}

/// Three numbers beside each other.
pub fn triple(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    v: &mut [f32; 3],
    speed: f32,
    low: f32,
) -> bool {
    label(ui, c, name);
    let (r, _) = line(ui, LINE, Sense::hover());
    let w = (r.width() - 12.0) / 3.0;
    let mut changed = false;
    for (i, v) in v.iter_mut().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(i as f32 * (w + 6.0), 0.0), vec2(w, LINE));
        changed |= number(
            ui,
            c,
            q,
            &format!("{name}{i}"),
            v,
            speed,
            (low, 9999.0),
            "",
            Some((["X", "Y", "Z"][i], AXES[i])),
        );
    }
    changed
}

/// One number with its name in front.
pub fn amount(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    v: &mut f32,
    speed: f32,
    range: (f32, f32),
    unit: &str,
) -> bool {
    let (r, _) = line(ui, LINE, Sense::hover());
    names(ui, c, r, name, hint);
    let q = Rect::from_min_max(pos2(r.right() - 104.0, r.top()), r.max);
    number(ui, c, q, name, v, speed, range, unit, None)
}

fn names(ui: &Ui, c: &Palette, r: Rect, name: &str, hint: &str) {
    look::short(
        ui.painter(),
        pos2(r.left() + 4.0, r.center().y),
        name,
        14.0,
        450.0,
        c.ink,
        r.width() - 60.0,
    );
    if !hint.is_empty() {
        let q = Rect::from_min_max(r.min, pos2(r.left() + r.width() * 0.6, r.bottom()));
        ui.interact(q, ui.scope_id().with(("about", name)), Sense::hover())
            .on_hover_ui(|ui| tip(ui, c, hint));
    }
}

/// A name and words that can be changed. `end` stands behind them and always stays.
pub fn text(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    v: &mut String,
    empty: &str,
    end: &str,
) -> bool {
    let (r, _) = line(ui, LINE, Sense::hover());
    names(ui, c, r, name, hint);
    let q = Rect::from_min_max(
        pos2(r.left() + (r.width() * 0.42).min(130.0), r.top()),
        r.max,
    );
    let old = v.clone();
    let wide = if end.is_empty() {
        0.0
    } else {
        look::galley(ui.painter(), end, 14.0, 500.0, c.muted, f32::INFINITY)
            .size()
            .x
            + 12.0
    };
    ui.painter().rect_filled(q, round(CORNER), c.fill);
    field(
        ui,
        c,
        Rect::from_min_max(q.min, pos2(q.right() - wide, q.bottom())),
        v,
        empty,
        None,
    );
    look::text(
        ui.painter(),
        pos2(q.right() - 12.0, q.center().y),
        Align2::RIGHT_CENTER,
        end,
        14.0,
        500.0,
        c.muted,
    );
    *v != old
}

/// On or off.
pub fn switch(ui: &mut Ui, c: &Palette, name: &str, hint: &str, on: &mut bool) -> bool {
    let (r, _) = line(ui, LINE, Sense::hover());
    let a = tap(ui, name, r);
    if a.clicked() {
        *on = !*on;
    }
    let (p, t) = (
        ui.painter(),
        ui.ctx().animate_bool_with_time(a.id.with("on"), *on, 0.14),
    );
    p.rect_filled(
        r,
        round(CORNER),
        c.fill.gamma_multiply(0.8 * look::lit(ui, &a)),
    );
    look::short(
        p,
        pos2(r.left() + 4.0, r.center().y),
        name,
        14.0,
        450.0,
        c.ink,
        r.width() - 60.0,
    );
    toggle(p, c, pos2(r.right() - 24.0, r.center().y), t);
    look::focus(p, &a, r.shrink(3.0), CORNER - 3.0);
    let clicked = a.clicked();
    if !hint.is_empty() {
        a.on_hover_ui(|ui| tip(ui, c, hint));
    }
    clicked
}

fn toggle(p: &Painter, c: &Palette, at: Pos2, t: f32) {
    let r = Rect::from_center_size(at, vec2(40.0, 24.0));
    p.rect_filled(
        r,
        round(12.0),
        look::mix(
            if c.dark {
                c.dots
            } else {
                Color32::from_gray(0xc4)
            },
            ORANGE,
            t,
        ),
    );
    p.circle_filled(
        pos2(egui::lerp(r.left() + 12.0..=r.right() - 12.0, t), at.y),
        9.0,
        Color32::WHITE,
    );
}

/// Buttons to choose one of a few things. They go on in the next line where there is no room.
pub fn choice<T: PartialEq + Copy>(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    v: &mut T,
    all: &[(T, &str)],
) -> bool {
    if !name.is_empty() {
        label(ui, c, name);
    }
    let width = ui.available_width();
    let sizes: Vec<f32> = all
        .iter()
        .map(|a| {
            look::galley(ui.painter(), a.1, 14.0, 500.0, c.ink, f32::INFINITY)
                .size()
                .x
                + 24.0
        })
        .collect();
    // First find the lines, then let each fill the whole width.
    let mut rows: Vec<(usize, usize, f32)> = vec![];
    for (i, s) in sizes.iter().enumerate() {
        match rows.last_mut() {
            Some(r) if r.2 + s + 4.0 <= width - 8.0 => (r.1, r.2) = (i + 1, r.2 + s + 4.0),
            _ => rows.push((i, i + 1, *s)),
        }
    }
    let (r, _) = line(ui, rows.len() as f32 * 34.0 + 4.0, Sense::hover());
    ui.painter().rect_filled(r, round(CORNER + 2.0), c.fill);
    let mut changed = false;
    for (n, (from, to, used)) in rows.iter().enumerate() {
        let more = if rows.len() == 1 || used / width > 0.6 {
            (width - 8.0 - used) / (to - from) as f32
        } else {
            0.0
        };
        let mut x = r.left() + 4.0;
        for i in *from..*to {
            let q = Rect::from_min_size(
                pos2(x, r.top() + 4.0 + n as f32 * 34.0),
                vec2(sizes[i] + more, 30.0),
            );
            let a = tap(ui, &format!("{name} {}", all[i].1), q);
            let on = *v == all[i].0;
            let t = ui.ctx().animate_bool_with_time(a.id.with("on"), on, 0.12);
            let p = ui.painter();
            if t > 0.0 {
                p.rect_filled(q, round(10.0), c.main.gamma_multiply(t));
            }
            if !on {
                p.rect_filled(
                    q,
                    round(10.0),
                    c.ink.gamma_multiply(0.06 * look::lit(ui, &a)),
                );
            }
            look::text(
                p,
                q.center(),
                Align2::CENTER_CENTER,
                all[i].1,
                14.0,
                500.0,
                look::mix(c.ink, c.on_main, t),
            );
            look::focus(p, &a, q.shrink(2.0), 8.0);
            if a.clicked() && !on {
                (*v, changed) = (all[i].0, true);
            }
            x = q.right() + 4.0;
        }
    }
    changed
}

/// A field that opens a list. Long lists can be searched. Gives back which one was chosen.
pub fn list(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    now: &str,
    all: &[(String, String)],
) -> Option<usize> {
    let (r, _) = line(ui, LINE, Sense::hover());
    names(ui, c, r, name, hint);
    let left = if name.is_empty() {
        r.left()
    } else {
        r.left() + (r.width() * 0.42).min(130.0)
    };
    list_at(
        ui,
        c,
        Rect::from_min_max(pos2(left, r.top()), r.max),
        name,
        now,
        all,
    )
}

pub fn list_at(
    ui: &mut Ui,
    c: &Palette,
    q: Rect,
    name: &str,
    now: &str,
    all: &[(String, String)],
) -> Option<usize> {
    let a = tap(ui, &format!("Choose {name}"), q);
    let p = ui.painter();
    p.rect_filled(q, round(CORNER), look::hover(c, c.fill, look::lit(ui, &a)));
    look::short(
        p,
        pos2(q.left() + 12.0, q.center().y),
        now,
        14.0,
        500.0,
        c.ink,
        q.width() - 40.0,
    );
    look::icon(
        p,
        icon::DOWN,
        pos2(q.right() - 17.0, q.center().y),
        13.0,
        2.4,
        c.muted,
    );
    look::focus(p, &a, q.shrink(3.0), CORNER - 3.0);
    let mut chosen = None;
    menu(c, &a, q.width().max(200.0), |ui| {
        let find = if all.len() > 9 {
            search(ui, c, "find in list")
        } else {
            String::new()
        };
        ScrollArea::vertical()
            .max_height(330.0)
            .min_scrolled_height(330.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, (name, about)) in all
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| find.is_empty() || a.0.to_lowercase().contains(&find))
                {
                    if entry(ui, c, name, about, name == now) {
                        chosen = Some(i);
                    }
                }
            });
    });
    chosen
}

/// A search field for a menu, with the focus in it. Gives back what to look for.
pub fn search(ui: &mut Ui, c: &Palette, name: &str) -> String {
    let (r, _) = line(ui, 36.0, Sense::hover());
    let id = ui.scope_id().with(name);
    let mut t: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let now = ui.ctx().cumulative_frame_nr();
    let first = ui
        .data(|d| d.get_temp::<u64>(id.with("seen")))
        .is_none_or(|n| n + 1 < now);
    ui.data_mut(|d| d.insert_temp(id.with("seen"), now));
    if first {
        t.clear();
    }
    let a = field(ui, c, r, &mut t, "Find", Some(icon::SEARCH));
    if first {
        a.request_focus();
    }
    let find = t.trim().to_lowercase();
    ui.data_mut(|d| d.insert_temp(id, t));
    find
}

/// A line of text to type.
pub fn field(
    ui: &mut Ui,
    c: &Palette,
    r: Rect,
    t: &mut String,
    hint: &str,
    path: Option<&str>,
) -> Response {
    let p = ui.painter().clone();
    p.rect_filled(r, round(CORNER), c.fill);
    let mut left = r.left() + 12.0;
    if let Some(path) = path {
        look::icon(
            &p,
            path,
            pos2(r.left() + 18.0, r.center().y),
            15.0,
            2.0,
            c.muted,
        );
        left += 20.0;
    }
    let ink = c.ink;
    let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| {
        ui.painter()
            .layout_job(look::job(t.as_str(), 14.0, 500.0, ink, f32::INFINITY))
    };
    let inside = Rect::from_min_max(
        pos2(left, r.center().y - 9.0),
        pos2(r.right() - 10.0, r.center().y + 9.0),
    );
    let edit = egui::TextEdit::singleline(t)
        .id(ui.scope_id().with(("field", hint, r.min.x as i32)))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(inside.width())
        .layouter(&mut lay);
    let a = ui.put(inside, edit);
    if t.is_empty() {
        look::text(
            &p,
            pos2(left, r.center().y),
            Align2::LEFT_CENTER,
            hint,
            14.0,
            400.0,
            c.muted,
        );
    }
    if a.has_focus() {
        p.rect_stroke(
            r,
            round(CORNER),
            Stroke::new(2.0, ORANGE),
            StrokeKind::Inside,
        );
    }
    a
}

/// One line of a menu.
pub fn entry(ui: &mut Ui, c: &Palette, name: &str, hint: &str, on: bool) -> bool {
    row(ui, c, name, None, "", hint, on)
}

/// One line of a menu with an icon, and the keys that do the same.
pub fn row(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    path: Option<&str>,
    keys: &str,
    hint: &str,
    on: bool,
) -> bool {
    let (r, _) = line(ui, 32.0, Sense::hover());
    let a = tap(ui, name, r);
    let (p, lit) = (ui.painter(), look::lit(ui, &a));
    p.rect_filled(
        r,
        round(9.0),
        if on {
            ORANGE.gamma_multiply(0.18)
        } else {
            c.fill.gamma_multiply(lit)
        },
    );
    let mut x = r.left() + 10.0;
    if let Some(path) = path {
        look::icon(
            p,
            path,
            pos2(x + 8.0, r.center().y),
            17.0,
            1.8,
            if lit > 0.5 { ORANGE } else { c.ink },
        );
        x += 27.0;
    }
    let k = look::text(
        p,
        pos2(r.right() - 10.0, r.center().y),
        Align2::RIGHT_CENTER,
        keys,
        12.5,
        450.0,
        c.muted,
    );
    look::short(
        p,
        pos2(x, r.center().y),
        name,
        14.0,
        if on { 600.0 } else { 450.0 },
        c.ink,
        k.left() - x - 6.0,
    );
    look::focus(p, &a, r.shrink(2.0), 8.0);
    let clicked = a.clicked();
    if clicked {
        ui.close();
    }
    if !hint.is_empty() {
        a.on_hover_ui(|ui| tip(ui, c, hint));
    }
    clicked
}

/// What opens below a button.
pub fn menu<R>(c: &Palette, a: &Response, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let shade = Color32::from_black_alpha(if c.dark { 130 } else { 46 });
    let frame = egui::Frame::new()
        .fill(c.panel)
        .corner_radius(18)
        .inner_margin(8.0)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: shade,
        });
    Popup::menu(a)
        .frame(frame)
        .gap(8.0)
        .width(width)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            calm_style(ui);
            ui.set_width(width);
            add(ui)
        })
        .map(|r| r.inner)
}

/// A colour, its value, and a picker behind it.
pub fn color(ui: &mut Ui, c: &Palette, name: &str, hint: &str, v: &mut Rgb) -> bool {
    let (r, _) = line(ui, LINE, Sense::hover());
    names(ui, c, r, name, hint);
    swatch(ui, c, r, name, v)
}

fn swatch(ui: &mut Ui, c: &Palette, r: Rect, name: &str, v: &mut Rgb) -> bool {
    let q = Rect::from_min_max(pos2(r.right() - 104.0, r.top()), r.max);
    let a = tap(ui, &format!("Colour {name}"), q);
    let p = ui.painter();
    p.rect_filled(q, round(CORNER), look::hover(c, c.fill, look::lit(ui, &a)));
    let dot = Rect::from_min_size(q.min + vec2(6.0, 6.0), vec2(24.0, 24.0));
    p.rect_filled(dot, round(8.0), paint(*v));
    p.rect_stroke(
        dot,
        round(8.0),
        Stroke::new(1.0, c.ink.gamma_multiply(0.18)),
        StrokeKind::Inside,
    );
    look::text(
        p,
        pos2(q.right() - 10.0, q.center().y),
        Align2::RIGHT_CENTER,
        &hex(*v),
        13.0,
        500.0,
        c.muted,
    );
    look::focus(p, &a, q.shrink(3.0), CORNER - 3.0);
    let old = *v;
    menu(c, &a, 244.0, |ui| picker(ui, c, v));
    *v != old
}

/// A colour that follows another one until somebody chooses it.
pub fn maybe(
    ui: &mut Ui,
    c: &Palette,
    name: &str,
    hint: &str,
    v: &mut Option<Rgb>,
    usual: Rgb,
) -> bool {
    let (r, _) = line(ui, LINE, Sense::hover());
    let old = *v;
    let mut on = v.is_some();
    let q = Rect::from_min_max(
        r.min,
        pos2(r.right() - if on { 108.0 } else { 0.0 }, r.bottom()),
    );
    let a = tap(ui, &format!("Own colour for {name}"), q);
    if a.clicked() {
        on = !on;
        *v = on.then_some(usual);
    }
    let (p, t) = (
        ui.painter(),
        ui.ctx().animate_bool_with_time(a.id.with("on"), on, 0.14),
    );
    look::short(
        p,
        pos2(r.left() + 4.0, r.center().y),
        name,
        14.0,
        450.0,
        c.ink,
        90.0,
    );
    toggle(
        p,
        c,
        pos2(
            if old.is_some() {
                r.right() - 132.0
            } else {
                r.right() - 24.0
            },
            r.center().y,
        ),
        t,
    );
    look::focus(p, &a, q.shrink(3.0), CORNER - 3.0);
    if !hint.is_empty() {
        a.on_hover_ui(|ui| tip(ui, c, hint));
    }
    if let (Some(v), true) = (v.as_mut(), old.is_some()) {
        swatch(ui, c, r, name, v);
    }
    *v != old
}

pub fn paint(v: Rgb) -> Color32 {
    Color32::from_rgb(v.0[0], v.0[1], v.0[2])
}
fn hex(v: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", v.0[0], v.0[1], v.0[2])
}
fn from_hex(t: &str) -> Option<Rgb> {
    let t = t.trim().trim_start_matches('#');
    let t = if t.len() == 3 {
        t.chars().flat_map(|c| [c, c]).collect()
    } else {
        t.to_string()
    };
    (t.len() == 6)
        .then(|| u32::from_str_radix(&t, 16).ok())
        .flatten()
        .map(Rgb::hex)
}

fn to_hsv(v: Rgb) -> [f32; 3] {
    let [r, g, b] = v.0.map(|x| x as f32 / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let d = high - low;
    let h = if d == 0.0 {
        0.0
    } else if high == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if high == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if high == 0.0 { 0.0 } else { d / high }, high]
}
fn from_hsv([h, s, v]: [f32; 3]) -> Rgb {
    let part = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    Rgb([part(5.0), part(3.0), part(1.0)])
}

/// The colours that were chosen last, the newest first.
fn recent(ui: &Ui) -> Vec<Rgb> {
    ui.data(|d| d.get_temp(Id::unique("recent colours")))
        .unwrap_or_else(|| {
            [
                0xff4b12, 0xf7f2ee, 0x140a06, 0xe0b050, 0x3d8ee8, 0x35b25f, 0xa3262c,
            ]
            .map(Rgb::hex)
            .to_vec()
        })
}

fn picker(ui: &mut Ui, c: &Palette, v: &mut Rgb) {
    let id = ui.scope_id().with("picker");
    // Grey has no hue of its own, so the last one is kept.
    let mut now: [f32; 3] = ui
        .data(|d| d.get_temp(id))
        .filter(|n| from_hsv(*n) == *v)
        .unwrap_or_else(|| to_hsv(*v));
    let (r, a) = line(ui, 168.0, Sense::click_and_drag());
    if let Some(at) = a.interact_pointer_pos() {
        now[1] = ((at.x - r.left()) / r.width()).clamp(0.0, 1.0);
        now[2] = 1.0 - ((at.y - r.top()) / r.height()).clamp(0.0, 1.0);
    }
    let p = ui.painter().clone();
    let mut m = Mesh::default();
    const N: usize = 12;
    for y in 0..=N {
        for x in 0..=N {
            let (s, t) = (x as f32 / N as f32, y as f32 / N as f32);
            m.colored_vertex(
                r.min + vec2(s * r.width(), t * r.height()),
                paint(from_hsv([now[0], s, 1.0 - t])),
            );
        }
    }
    let w = N as u32 + 1;
    for i in (0..w * w - w).filter(|i| i % w != w - 1) {
        m.add_triangle(i, i + 1, i + w);
        m.add_triangle(i + 1, i + w, i + w + 1);
    }
    p.add(m);
    // Round its corners with the colour of the panel around it.
    p.rect_stroke(
        r,
        round(13.0),
        Stroke::new(6.0, c.panel),
        StrokeKind::Outside,
    );
    let at = pos2(
        r.left() + now[1] * r.width(),
        r.bottom() - now[2] * r.height(),
    );
    p.circle(
        at,
        8.0,
        paint(from_hsv(now)),
        Stroke::new(3.0, Color32::WHITE),
    );
    p.circle_stroke(at, 10.0, Stroke::new(1.0, Color32::from_black_alpha(90)));

    let (h, b) = line(ui, 22.0, Sense::click_and_drag());
    if let Some(at) = b.interact_pointer_pos() {
        now[0] = ((at.x - h.left()) / h.width()).clamp(0.0, 0.9999);
    }
    let mut m = Mesh::default();
    for i in 0..=36u32 {
        let t = i as f32 / 36.0;
        let color = paint(from_hsv([t.min(0.9999), 1.0, 1.0]));
        let x = h.left() + t * h.width();
        m.colored_vertex(pos2(x, h.top() + 4.0), color);
        m.colored_vertex(pos2(x, h.bottom() - 4.0), color);
        if i > 0 {
            let n = i * 2;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(m);
    p.rect_stroke(
        h.shrink2(vec2(0.0, 4.0)),
        round(7.0),
        Stroke::new(4.0, c.panel),
        StrokeKind::Outside,
    );
    let x = h.left() + now[0] * h.width();
    p.circle(
        pos2(x.clamp(h.left() + 7.0, h.right() - 7.0), h.center().y),
        8.0,
        paint(from_hsv([now[0], 1.0, 1.0])),
        Stroke::new(3.0, Color32::WHITE),
    );

    let before = *v;
    if from_hsv(now) != *v {
        *v = from_hsv(now);
    }
    let (t, _) = line(ui, 36.0, Sense::hover());
    let hid = id.with("hex");
    let mut words: String = ui.data(|d| d.get_temp(hid)).unwrap_or_else(|| hex(*v));
    let f = field(
        ui,
        c,
        Rect::from_min_size(t.min, vec2(112.0, 36.0)),
        &mut words,
        "Colour value",
        None,
    );
    if f.has_focus() {
        if f.changed()
            && let Some(n) = from_hex(&words)
        {
            (*v, now) = (n, to_hsv(n));
        }
        ui.data_mut(|d| d.insert_temp(hid, words));
    } else {
        ui.data_mut(|d| d.remove::<String>(hid));
    }
    let q = Rect::from_min_max(pos2(t.left() + 120.0, t.top()), t.max);
    p.rect_filled(q, round(CORNER), paint(*v));
    p.rect_stroke(
        q,
        round(CORNER),
        Stroke::new(1.0, c.ink.gamma_multiply(0.15)),
        StrokeKind::Inside,
    );
    ui.data_mut(|d| d.insert_temp(id, now));

    let (w, _) = line(ui, 28.0, Sense::hover());
    let mut last = recent(ui);
    for (i, k) in last.iter().take(8).enumerate() {
        let q = Rect::from_min_size(w.min + vec2(i as f32 * 30.6, 2.0), Vec2::splat(25.0));
        let a = tap(ui, &format!("Recent colour {i}"), q);
        p.rect_filled(q.expand(look::lit(ui, &a)), round(8.0), paint(*k));
        p.rect_stroke(
            q,
            round(8.0),
            Stroke::new(1.0, c.ink.gamma_multiply(0.18)),
            StrokeKind::Inside,
        );
        if a.clicked() {
            *v = *k;
        }
    }
    // Only what somebody stops at is worth keeping.
    let moving = ui.input(|i| i.pointer.any_down());
    let start = id.with("start");
    if *v != before {
        ui.data_mut(|d| d.insert_temp(start, true));
    }
    if !moving && ui.data(|d| d.get_temp::<bool>(start)).unwrap_or(false) {
        ui.data_mut(|d| d.remove::<bool>(start));
        last.retain(|k| k != v);
        last.insert(0, *v);
        last.truncate(8);
        ui.data_mut(|d| d.insert_temp(Id::unique("recent colours"), last));
    }
}

/// A round knob, turned by dragging up and down. `show` writes its value.
#[allow(clippy::too_many_arguments)]
pub fn knob(
    ui: &mut Ui,
    c: &Palette,
    at: Pos2,
    radius: f32,
    name: &str,
    v: &mut f32,
    (low, high): (f32, f32),
    usual: f32,
    show: impl Fn(f32) -> String,
) -> bool {
    let r = Rect::from_center_size(at, Vec2::splat(radius * 2.0 + 6.0));
    let id = ui.scope_id().with(("knob", name));
    let a = ui.interact(r, id, Sense::click_and_drag());
    let old = *v;
    if a.dragged() {
        let d = a.drag_delta();
        let k = if ui.input(|i| i.modifiers.shift) {
            0.15
        } else {
            1.0
        };
        *v = (*v + (d.x - d.y) / 160.0 * k * (high - low)).clamp(low, high);
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    } else if a.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if a.double_clicked() || a.secondary_clicked() {
        *v = usual;
    }
    let (p, lit) = (
        ui.painter(),
        ui.ctx()
            .animate_bool_with_time(id.with("lit"), a.hovered() || a.dragged(), 0.12),
    );
    let part = |v: f32| ((v - low) / (high - low)).clamp(0.0, 1.0) * 0.75;
    // Both begin at the lower left and go around the top.
    look::arc(
        p,
        at,
        radius,
        0.625,
        0.75,
        Stroke::new(3.0, c.dots.gamma_multiply(0.7)),
    );
    // A value with a middle fills up from there.
    let (from, to) = (if low < 0.0 { part(0.0) } else { 0.0 }, part(*v));
    if (to - from).abs() > 0.004 {
        look::arc(
            p,
            at,
            radius,
            0.625 + from.min(to),
            (to - from).abs(),
            Stroke::new(3.0, ORANGE),
        );
    }
    let inner = radius - 5.5;
    p.circle_filled(
        at,
        inner,
        look::mix(c.tile, Color32::from_gray(0x44), lit * 0.45),
    );
    let turn = Vec2::angled((0.625 + to - 0.25) * std::f32::consts::TAU);
    p.line_segment(
        [at + turn * inner * 0.45, at + turn * inner * 0.88],
        Stroke::new(2.4, HOT),
    );
    let below = if a.hovered() || a.dragged() {
        show(*v)
    } else {
        name.to_string()
    };
    look::text(
        p,
        pos2(at.x, at.y + radius + 5.0),
        Align2::CENTER_TOP,
        &below,
        11.5,
        500.0,
        if lit > 0.5 { c.ink } else { c.muted },
    );
    *v != old
}

/// An icon that can be pressed, for bars of tools. `on` for the one in use.
pub fn tool(ui: &Ui, c: &Palette, at: Pos2, name: &str, keys: &str, path: &str, on: bool) -> bool {
    let r = Rect::from_center_size(at, Vec2::splat(38.0));
    let a = tap(ui, name, r);
    let t = ui.ctx().animate_bool_with_time(a.id.with("on"), on, 0.12);
    let p = ui.painter();
    p.rect_filled(
        r,
        round(13.0),
        look::mix(c.fill.gamma_multiply(look::lit(ui, &a)), c.main, t),
    );
    look::icon(p, path, at, 19.0, 1.8, look::mix(c.ink, c.on_main, t));
    look::focus(p, &a, r.shrink(2.0), 11.0);
    let clicked = a.clicked();
    a.on_hover_ui(|ui| {
        tip(
            ui,
            c,
            &if keys.is_empty() {
                name.to_string()
            } else {
                format!("{name}   {keys}")
            },
        )
    });
    clicked
}

/// The same for something that can't be pressed right now.
pub fn tool_if(
    ui: &Ui,
    c: &Palette,
    at: Pos2,
    name: &str,
    keys: &str,
    path: &str,
    can: bool,
) -> bool {
    if can {
        return tool(ui, c, at, name, keys, path, false);
    }
    look::icon(
        ui.painter(),
        path,
        at,
        19.0,
        1.8,
        c.muted.gamma_multiply(0.45),
    );
    false
}

/// A button over the whole width of a panel.
pub fn wide(ui: &mut Ui, c: &Palette, name: &str, path: Option<&str>, kind: Kind) -> bool {
    let (r, _) = line(ui, 42.0, Sense::hover());
    let a = tap(ui, name, r);
    let (p, t) = (ui.painter(), look::lit(ui, &a));
    let (fill, ink) = match kind {
        Kind::Main => (look::mix(c.main, Color32::WHITE, t * 0.13), c.on_main),
        Kind::Hot => (look::mix(ORANGE, Color32::WHITE, t * 0.13), EMBER),
        Kind::Plain => (look::hover(c, c.fill, t), c.ink),
    };
    p.rect_filled(r, round(21.0), fill);
    let g = look::galley(p, name, 14.5, 550.0, ink, f32::INFINITY);
    let room = if path.is_some() { 26.0 } else { 0.0 };
    let x = r.center().x - (g.size().x + room) * 0.5;
    if let Some(path) = path {
        look::icon(p, path, pos2(x + 8.0, r.center().y), 17.0, 2.0, ink);
    }
    p.galley(pos2(x + room, r.center().y - g.size().y * 0.5), g, ink);
    look::focus(p, &a, r, 21.0);
    a.clicked()
}

// Small ones for a bar, one beside the other.

/// Shows what is chosen, and opens a menu.
pub fn pick(ui: &mut Ui, c: &Palette, words: &str, dot: Option<Color32>) -> Response {
    let g = look::galley(ui.painter(), words, 13.5, 550.0, c.ink, f32::INFINITY);
    let more = if dot.is_some() { 16.0 } else { 0.0 };
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 40.0 + more, 30.0), Sense::hover());
    let a = tap(ui, words, r);
    let p = ui.painter();
    p.rect_filled(r, round(15.0), look::hover(c, c.fill, look::lit(ui, &a)));
    if let Some(d) = dot {
        p.circle_filled(pos2(r.left() + 16.0, r.center().y), 5.0, d);
    }
    p.galley(
        pos2(r.left() + 12.0 + more, r.center().y - g.size().y * 0.5),
        g,
        c.ink,
    );
    look::icon(
        p,
        icon::DOWN,
        pos2(r.right() - 15.0, r.center().y),
        11.0,
        2.6,
        c.muted,
    );
    look::focus(p, &a, r.shrink(2.0), 13.0);
    a
}
pub fn small(ui: &mut Ui, c: &Palette, words: &str, hint: &str) -> Response {
    let g = look::galley(ui.painter(), words, 13.5, 550.0, c.ink, f32::INFINITY);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 30.0), Sense::hover());
    let a = tap(ui, words, r);
    let p = ui.painter();
    p.rect_filled(r, round(15.0), look::hover(c, c.fill, look::lit(ui, &a)));
    p.galley(r.center() - g.size() * 0.5, g, c.ink);
    look::focus(p, &a, r.shrink(2.0), 13.0);
    if hint.is_empty() {
        a
    } else {
        a.on_hover_text(hint)
    }
}
/// A quiet remark at the end of a bar, where there is room for it.
pub fn aside(ui: &mut Ui, c: &Palette, words: &str) {
    let g = look::galley(ui.painter(), words, 12.5, 420.0, c.muted, f32::INFINITY);
    if g.size().x + 8.0 < ui.available_width() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        ui.painter().galley(
            pos2(
                r.right() - g.size().x - 4.0,
                r.center().y - g.size().y * 0.5,
            ),
            g,
            c.muted,
        );
    }
}

pub type Texture = (egui::TextureId, Vec2);

/// A picture with its name below. Without a picture, `path` is the icon in its place.
#[allow(clippy::too_many_arguments)]
pub fn card(
    ui: &Ui,
    c: &Palette,
    r: Rect,
    name: &str,
    picture: Option<Texture>,
    path: &str,
    on: bool,
    sense: Sense,
) -> Response {
    let q = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 24.0));
    let a = ui.interact(r, ui.scope_id().with(("card", name)), sense);
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if a.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let (p, lit) = (ui.painter(), look::lit(ui, &a));
    let corner = (q.height() * 0.18).clamp(10.0, 18.0);
    match picture {
        Some(t) => look::picture(p, t, q, corner, Color32::WHITE),
        None => {
            p.rect_filled(q, round(corner), look::hover(c, c.fill, lit));
            look::icon(
                p,
                path,
                q.center(),
                (q.height() * 0.42).min(40.0),
                1.6,
                c.ink,
            );
        }
    }
    let ring = ui
        .ctx()
        .animate_bool_with_time(a.id.with("on"), on, 0.12)
        .max(lit * 0.55);
    if ring > 0.0 {
        p.rect_stroke(
            q,
            round(corner),
            Stroke::new(3.0, ORANGE.gamma_multiply(ring)),
            StrokeKind::Inside,
        );
    }
    let g = {
        let mut j = look::job(
            name,
            13.0,
            if on { 600.0 } else { 500.0 },
            c.ink,
            r.width() - 4.0,
        );
        j.wrap.max_rows = 1;
        j.wrap.break_anywhere = true;
        p.layout_job(j)
    };
    p.galley(
        pos2(r.center().x - g.size().x * 0.5, q.bottom() + 5.0),
        g,
        c.ink,
    );
    look::focus(p, &a, q, corner);
    a
}

/// A name from a file or a list as people write it.
pub fn spoken(name: &str) -> String {
    let name = name
        .rsplit('/')
        .next()
        .unwrap_or(name)
        .replace(['-', '_'], " ");
    let mut all = name.chars();
    all.next()
        .map(|f| f.to_uppercase().chain(all).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_can_be_sums() {
        for (t, v) in [
            ("3*0.25", 0.75),
            ("-2", -2.0),
            ("1+2*3", 7.0),
            ("10-4-3", 3.0),
            ("1,5 m", 1.5),
            ("90°", 90.0),
            ("2*-1", -2.0),
        ] {
            assert_eq!(sum(t), Some(v), "{t}");
        }
        assert_eq!((sum("1/0"), sum("abc"), sum("")), (None, None, None));
    }

    #[test]
    fn colours_survive_the_picker() {
        for v in [
            0xff4b12, 0x000000, 0xffffff, 0x3d8ee8, 0x808080, 0x12ff4b, 0xa3262c,
        ] {
            assert_eq!(from_hsv(to_hsv(Rgb::hex(v))), Rgb::hex(v), "{v:x}");
        }
        assert_eq!(
            (from_hex("#fff"), from_hex("12"), from_hex("1a2b3c")),
            (Some(Rgb::hex(0xffffff)), None, Some(Rgb::hex(0x1a2b3c)))
        );
    }

    #[test]
    fn numbers_are_written_short() {
        assert_eq!(
            [
                plain(1.0, 2),
                plain(0.5, 2),
                plain(100.0, 0),
                plain(-0.001, 2),
                plain(-10.25, 2)
            ],
            ["1", "0.5", "100", "0", "-10.25"]
        );
    }
}

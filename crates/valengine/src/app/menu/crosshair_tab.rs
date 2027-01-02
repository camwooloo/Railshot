//! The crosshair, with every option of the game: the preview, the profiles and the lines.
use super::kit::{Look, MenuKit, UNDER_SUBTABS, cream};
use super::rows::span;
use super::{CROSSHAIR, upper};
use crate::app::App;
use crate::settings::MAX_CROSSHAIRS;
use crate::ui::crosshair::{COLORS, Crosshair, CrosshairLayer, CrosshairLines};
use crate::ui::crosshair_view::{Opens, draw_crosshair, draw_scope_dot};
use crate::ui::game::art::{Face, color, full};

const TALL: f32 = 170.0;
const GAP: f32 = 8.0;
const NAMES: [&str; 9] = [
    "White",
    "Green",
    "Yellow Green",
    "Green Yellow",
    "Yellow",
    "Cyan",
    "Pink",
    "Red",
    "Custom",
];
const CUSTOM: usize = 8;

fn color_rows(kit: &mut MenuKit, name: &str, color: &mut i32, rgba: &mut u32, own: &mut bool) {
    let mut samples = COLORS.to_vec();
    samples.push(*rgba >> 8);
    let mut q = if *own {
        CUSTOM
    } else {
        (*color).clamp(0, CUSTOM as i32) as usize
    };
    if kit.dropdown(name, &mut q, &NAMES, None, &samples) {
        *color = q as i32;
        *own = q == CUSTOM;
    }
    if q == CUSTOM {
        kit.inside(true);
        kit.color("Custom Color", rgba);
        kit.inside(false);
    }
}

fn whole(kit: &mut MenuKit, name: &str, v: &mut f32, most: f32) {
    kit.slider(name, v, &span(0.0, most, 0), None);
}

fn real(kit: &mut MenuKit, name: &str, v: &mut f32, most: f32) {
    kit.slider(name, v, &span(0.0, most, 3), None);
}

/// Inner or outer lines.
fn line_rows(kit: &mut MenuKit, which: &str, l: &mut CrosshairLines, longest: f32, farthest: f32) {
    let name = |what: &str| format!("{which} Line{what}");
    kit.section(&upper(&name("s")));
    kit.desk.push(which);
    kit.on_off(&format!("Show {which} Lines"), &mut l.shows, None);
    if l.shows {
        real(kit, &name(" Opacity"), &mut l.opacity, 1.0);
        whole(kit, &name(" Length"), &mut l.length, longest);
        if kit.on_off("Independent Vertical Length", &mut l.separate, None) {
            l.vertical = l.length;
        }
        kit.inside(true);
        if l.separate {
            whole(kit, &name(" Length (Vertical)"), &mut l.vertical, 20.0);
        } else {
            l.vertical = l.length;
        }
        kit.inside(false);
        whole(kit, &name(" Thickness"), &mut l.thickness, 10.0);
        whole(kit, &name(" Offset"), &mut l.offset, farthest);
        kit.on_off("Movement Error", &mut l.movement, None);
        kit.inside(true);
        if l.movement {
            real(kit, "Movement Error Multiplier", &mut l.movement_scale, 3.0);
        }
        kit.inside(false);
        kit.on_off("Firing Error", &mut l.shot, None);
        kit.inside(true);
        if l.shot {
            real(kit, "Firing Error Multiplier", &mut l.firing_scale, 3.0);
        }
        kit.inside(false);
    }
    kit.desk.pop();
}

/// One of the two screens of the crosshair: normal or aiming. `primary`: what only the first has.
fn layer_rows(kit: &mut MenuKit, m: &mut CrosshairLayer, primary: Option<[&mut bool; 2]>) {
    kit.section("CROSSHAIR");
    color_rows(
        kit,
        "Crosshair Color",
        &mut m.color,
        &mut m.rgba,
        &mut m.custom_color,
    );
    let thick = span(1.0, 6.0, 0);
    kit.on_off("Outlines", &mut m.outline, None);
    if m.outline {
        kit.inside(true);
        real(kit, "Outline Opacity", &mut m.outline_opacity, 1.0);
        kit.slider("Outline Thickness", &mut m.outline_thickness, &thick, None);
        kit.inside(false);
    }
    kit.on_off("Center Dot", &mut m.point, None);
    if m.point {
        kit.inside(true);
        real(kit, "Center Dot Opacity", &mut m.dot_opacity, 1.0);
        kit.slider("Center Dot Thickness", &mut m.dot_thickness, &thick, None);
        kit.inside(false);
    }
    if let Some([fades, spectated]) = primary {
        kit.on_off("Fade Crosshair With Firing Error", fades, None);
        kit.on_off("Show Spectated Player's Crosshair", spectated, None);
    }
    kit.on_off(
        "Override Firing Error Offset With Crosshair Offset",
        &mut m.no_min_error,
        None,
    );
    line_rows(kit, "Inner", &mut m.inside, 20.0, 20.0);
    line_rows(kit, "Outer", &mut m.outside, 10.0, 40.0);
}

fn general_rows(kit: &mut MenuKit, all: &mut [Crosshair], current: &mut f32, show: &mut f32) {
    kit.section("CROSSHAIR PROFILE");
    let names: Vec<String> = all.iter().map(|q| q.name.clone()).collect();
    let mut which = *current as usize;
    if kit.dropdown("Crosshair Profile", &mut which, &names, None, &[]) {
        *current = which as f32;
    }
    let now = &mut all[*current as usize];
    let mut name = now.name.clone();
    if kit.text_row("Crosshair Profile Name", &mut name, 48, "", None) {
        name.retain(|q| !matches!(q, '\t' | '\n' | '\r'));
        now.name = name;
    }
    kit.section("GENERAL");
    let mut off = *show <= 0.0;
    if kit.on_off("Disable Crosshair", &mut off, None) {
        *show = if off { 0.0 } else { 1.0 };
    }
    kit.on_off("Use Advanced Options", &mut now.advanced, None);
    kit.on_off(
        "Override All Primary Crosshairs With My Primary Crosshair",
        &mut now.primary_for_all,
        None,
    );
    let copies = &mut now.primary_when_aiming;
    if kit.on_off("Copy Primary Crosshair for Aim Down Sights", copies, None)
        && !*copies
        && now.sight.color == 0
    {
        now.sight = now.primary.clone();
    }
}

impl App {
    pub(super) fn crosshair_page(&mut self, kit: &mut MenuKit) {
        self.crosshair_profiles(kit);
        let sub = self.menus.sub[CROSSHAIR];
        // the buttons above may have changed the profile in use
        self.crosshair_preview(kit);
        let pages = ["GENERAL", "PRIMARY", "AIM DOWN SIGHTS", "SNIPER SCOPE"];
        kit.subtabs(&pages, sub);
        kit.begin_list("crosshair", UNDER_SUBTABS + TALL + 14.0);
        let s = &mut self.settings;
        if sub == 0 {
            general_rows(
                kit,
                &mut s.crosshairs,
                &mut s.current_crosshair,
                &mut s.show_crosshair,
            );
            return kit.end_list();
        }
        let c = &mut s.crosshairs[s.current_crosshair as usize];
        match sub {
            1 => {
                let own = [&mut c.fade_on_shot, &mut c.spectated];
                layer_rows(kit, &mut c.primary, Some(own));
            }
            2 if c.primary_when_aiming => kit.note("It copies the primary crosshair. Turn off \"Copy Primary Crosshair for Aim Down Sights\", in General, to have another one here."),
            2 => layer_rows(kit, &mut c.sight, None),
            _ => {
                let l = &mut c.scope;
                kit.section("CENTER DOT");
                kit.on_off("Center Dot", &mut l.point, None);
                if l.point {
                    color_rows(kit, "Center Dot Color", &mut l.color, &mut l.rgba, &mut l.custom_color);
                    real(kit, "Center Dot Opacity", &mut l.opacity, 1.0);
                    real(kit, "Center Dot Thickness", &mut l.size, 4.0);
                }
            }
        }
        kit.end_list();
    }

    fn crosshair_preview(&mut self, kit: &mut MenuKit) {
        let c = self.settings.crosshair();
        let (left, y) = (kit.list_left(), UNDER_SUBTABS);
        let each = (kit.list_wide() - 2.0 * GAP) / 3.0;
        let (screen, unit) = (kit.desk.screen[1], kit.art.unit());
        // over something light, something in between and something dark
        let behind = [
            full(0.578, 0.434, 0.262),
            full(0.107, 0.138, 0.181),
            full(0.013, 0.014, 0.019),
        ];
        let names = ["PRIMARY", "AIM DOWN SIGHTS", "SNIPER SCOPE"];
        for k in 0..3 {
            let at = [left + k as f32 * (each + GAP), y];
            let size = [each, TALL];
            kit.art.rect(at, size, behind[k]);
            let middle = [0, 1].map(|e| ((at[e] + size[e] / 2.0) * unit).floor());
            let (p, q) = (kit.pixels(at), kit.pixels([at[0] + each, at[1] + TALL]));
            let least = 3.3 * unit;
            let l = &mut kit.art.list;
            l.push_clip(p, q, true);
            if k < 2 {
                let opens = Opens {
                    shot: least,
                    movement: 0.0,
                    minimum: least,
                };
                draw_crosshair(l, c.layer_for(k == 1), middle, opens, 1.0, false);
            } else if c.scope.point {
                draw_scope_dot(l, &c.scope, middle, screen);
            }
            l.pop_clip();
            let words = |by: f32| [at[0] + by, at[1] + by - 2.0];
            let shade = color(0.0, 0.0, 0.0, 0.7);
            (kit.art).text(Face::Medium, 10.0, words(13.0), names[k], shade);
            (kit.art).text(Face::Medium, 10.0, words(12.0), names[k], cream(1.0));
            kit.border(at, size, cream(0.3));
        }
    }

    fn add_crosshair(&mut self, fresh: Crosshair) {
        let s = &mut self.settings;
        s.crosshairs.push(fresh);
        s.current_crosshair = (s.crosshairs.len() - 1) as f32;
    }

    /// The column on the left: what is done with the profile as a whole.
    fn crosshair_profiles(&mut self, kit: &mut MenuKit) {
        let which = self.settings.current_crosshair as usize;
        let fits = self.settings.crosshairs.len() < MAX_CROSSHAIRS;
        let now = self.settings.crosshairs[which].clone();
        kit.side_title("CROSSHAIR PROFILE", &now.name);
        if kit.side_with("DUPLICATE", Look::Plain, fits) {
            let name = format!("{} (Copy)", now.name);
            return self.add_crosshair(Crosshair { name, ..now });
        }
        if kit.side("COPY PROFILE CODE") {
            kit.clipboard.write(&now.write());
            self.menus.crosshair_notice = "Profile code copied to the clipboard.".into();
        }
        if kit.side("IMPORT PROFILE CODE") {
            let copied = kit.clipboard.read().unwrap_or_default();
            let read = if !fits {
                Err("You have reached the maximum number of profiles.".into())
            } else if copied.is_empty() {
                Err("Copy a profile code first: it is taken from the clipboard.".into())
            } else {
                Crosshair::read(&copied, "Imported Profile")
            };
            match read {
                Ok(fresh) => {
                    self.menus.crosshair_notice = "Profile imported.".into();
                    return self.add_crosshair(fresh);
                }
                Err(e) => self.menus.crosshair_notice = e,
            }
        }
        if kit.side("RESET PROFILE") {
            kit.ask("reset crosshair");
        }
        if self.settings.crosshairs.len() > 1 && kit.side("DELETE PROFILE") {
            kit.ask("delete crosshair");
        }
        if !self.menus.crosshair_notice.is_empty() {
            kit.side_text(&self.menus.crosshair_notice);
        }
        let text = format!("\"{}\" goes back to the default crosshair.", now.name);
        if kit.confirm("reset crosshair", "RESET PROFILE", &text, "RESET", None) {
            self.settings.crosshairs[which] = Crosshair {
                name: now.name.clone(),
                ..Default::default()
            };
        }
        let text = format!("Delete \"{}\"?", now.name);
        if kit.confirm("delete crosshair", "DELETE PROFILE", &text, "DELETE", None) {
            let s = &mut self.settings;
            s.crosshairs.remove(which);
            s.current_crosshair = which.min(s.crosshairs.len() - 1) as f32;
        }
    }
}

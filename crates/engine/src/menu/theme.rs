//! Themes: colours, letters and shapes that fit together, so that any screen looks finished in every kind of game.

use super::{Paint, Role, Screen, Shape};
use crate::scene::Rgb;
use egui::Color32;

pub struct Theme {
    pub name: &'static str,
    pub about: &'static str,
    /// In the order of `Role::ALL`.
    colors: [u32; 10],
    /// For titles and for everything else.
    pub title: &'static str,
    pub font: &'static str,
    /// The size of letters is multiplied by this, as some are drawn larger than others.
    pub scale: f32,
    pub weight: f32,
    pub shape: Shape,
    pub corner: f32,
    pub line_width: f32,
    /// How strong shadows are, and whether they are hard as in a comic.
    pub shadow: f32,
    pub hard: bool,
    /// How much things that stand out shine.
    pub glow: f32,
    pub capitals: bool,
    /// How solid panels are, from 0 to 100.
    pub solid: u8,
    /// The graphics styles that it is for.
    pub fits: &'static [&'static str],
}

pub const ALL: &[Theme] = &[
    Theme {
        name: "clean",
        about: "Dark glass with white letters and one warm colour. Fits everything",
        colors: [
            0xffffff, 0xb4b8c2, 0x15171c, 0x2a2e37, 0x4a505c, 0xff6a2c, 0x180a04, 0x5fd68b,
            0xff5a5a, 0x0b0c10,
        ],
        title: "onest",
        font: "onest",
        scale: 1.0,
        weight: 500.0,
        shape: Shape::Round,
        corner: 18.0,
        line_width: 0.0,
        shadow: 24.0,
        hard: false,
        glow: 0.0,
        capitals: false,
        solid: 88,
        fits: &["realistic-day", "overcast", "winter", "golden-hour"],
    },
    Theme {
        name: "ember",
        about: "Dark fantasy: old gold lines on black stone, carved letters",
        colors: [
            0xf3e6cf, 0xa9977c, 0x120d0b, 0x2a1d17, 0x8a6a3c, 0xd9a441, 0x1b0f05, 0x8fbf6a,
            0xc8382c, 0x0a0605,
        ],
        title: "cinzel",
        font: "marcellus",
        scale: 1.04,
        weight: 600.0,
        shape: Shape::Cut,
        corner: 12.0,
        line_width: 2.0,
        shadow: 30.0,
        hard: false,
        glow: 14.0,
        capitals: false,
        solid: 90,
        fits: &[
            "dark-hall",
            "dark-anime",
            "crimson-hall",
            "red-moor",
            "horror",
        ],
    },
    Theme {
        name: "shrine",
        about: "Bright and airy for anime games: white paper, deep blue letters, a red seal",
        colors: [
            0x24304f, 0x6b7690, 0xfbf8f2, 0xe6e2da, 0xc9b88f, 0xe2574c, 0xffffff, 0x4fa88a,
            0xd6404f, 0xdfeaf5,
        ],
        title: "marcellus",
        font: "marcellus",
        scale: 1.05,
        weight: 500.0,
        shape: Shape::Brush,
        corner: 10.0,
        line_width: 1.5,
        shadow: 18.0,
        hard: false,
        glow: 0.0,
        capitals: false,
        solid: 92,
        fits: &["anime", "anime-2d", "dreamy-pastel"],
    },
    Theme {
        name: "neon",
        about: "Slanted, glowing and electric, for cities at night and racing",
        colors: [
            0xeafcff, 0x86a7c9, 0x0a0b1e, 0x1b1c3d, 0x2de2e6, 0xff2a8a, 0xffffff, 0x2dffa8,
            0xff4d4d, 0x07061a,
        ],
        title: "orbitron",
        font: "rajdhani",
        scale: 1.12,
        weight: 600.0,
        shape: Shape::Slant,
        corner: 16.0,
        line_width: 2.0,
        shadow: 0.0,
        hard: false,
        glow: 22.0,
        capitals: true,
        solid: 84,
        fits: &["rainy-neon"],
    },
    Theme {
        name: "orbit",
        about: "Calm instruments of a space ship: thin lines, cut corners, cold light",
        colors: [
            0xe8f3ff, 0x8ba3ba, 0x0c141d, 0x1b2836, 0x3f6078, 0x6fd3ff, 0x04121c, 0x74e0a5,
            0xff6b57, 0x060b11,
        ],
        title: "orbitron",
        font: "rajdhani",
        scale: 1.12,
        weight: 600.0,
        shape: Shape::Cut,
        corner: 14.0,
        line_width: 1.5,
        shadow: 0.0,
        hard: false,
        glow: 10.0,
        capitals: true,
        solid: 86,
        fits: &["space", "moonlit-night"],
    },
    Theme {
        name: "pixel",
        about: "Big square pixels as on an old console",
        colors: [
            0xfdf7e3, 0xa9b0d6, 0x23234a, 0x12122b, 0xfdf7e3, 0xffcc33, 0x23234a, 0x63d86a,
            0xf2555a, 0x14142e,
        ],
        title: "pressstart2p",
        font: "pressstart2p",
        scale: 0.68,
        weight: 400.0,
        shape: Shape::Round,
        corner: 0.0,
        line_width: 6.0,
        shadow: 10.0,
        hard: true,
        glow: 0.0,
        capitals: false,
        solid: 100,
        fits: &["retro-pixel"],
    },
    Theme {
        name: "toy",
        about: "Round, thick and cheerful, for games that make people smile",
        colors: [
            0x3b2a55, 0x8b7ba6, 0xffffff, 0xe9e1f5, 0x3b2a55, 0xffb020, 0x3b2a55, 0x4cc96b,
            0xff5d73, 0x8fd6ff,
        ],
        title: "fredoka",
        font: "fredoka",
        scale: 1.06,
        weight: 600.0,
        shape: Shape::Round,
        corner: 30.0,
        line_width: 5.0,
        shadow: 8.0,
        hard: true,
        glow: 0.0,
        capitals: false,
        solid: 100,
        fits: &["cartoon", "low-poly"],
    },
    Theme {
        name: "comic",
        about: "Ink, paper and one loud colour, like a printed comic",
        colors: [
            0x111111, 0x5d5a55, 0xfffbef, 0xe8e1cf, 0x111111, 0xffd60a, 0x111111, 0x2aa84a,
            0xe63022, 0xf2ead6,
        ],
        title: "bangers",
        font: "bangers",
        scale: 1.12,
        weight: 400.0,
        shape: Shape::Slant,
        corner: 10.0,
        line_width: 5.0,
        shadow: 12.0,
        hard: true,
        glow: 0.0,
        capitals: false,
        solid: 100,
        fits: &["comic-ink", "noir"],
    },
    Theme {
        name: "journal",
        about: "Brown paper and handwriting, for cosy games and adventures",
        colors: [
            0x4a3424, 0x8d7359, 0xf3e4c6, 0xdcc7a1, 0xa98a60, 0xb5562f, 0xfff4de, 0x6b8f47,
            0xa63a2a, 0x3a2a1e,
        ],
        title: "patrickhand",
        font: "patrickhand",
        scale: 1.16,
        weight: 400.0,
        shape: Shape::Round,
        corner: 8.0,
        line_width: 2.0,
        shadow: 16.0,
        hard: false,
        glow: 0.0,
        capitals: false,
        solid: 96,
        fits: &["hand-painted"],
    },
];

pub fn find(name: &str) -> Option<&'static Theme> {
    ALL.iter().find(|t| t.name == name)
}
pub fn names() -> String {
    ALL.iter().map(|t| t.name).collect::<Vec<_>>().join(", ")
}
/// The theme that goes with a graphics style.
pub fn for_style(style: &str) -> &'static str {
    ALL.iter()
        .find(|t| t.fits.contains(&style))
        .map_or(ALL[0].name, |t| t.name)
}

/// A theme with the colours that a screen has changed.
#[derive(Clone, Copy)]
pub struct Skin {
    pub theme: &'static Theme,
    colors: [Rgb; 10],
}

impl Skin {
    /// `usual` is the theme of the scene, for screens that don't choose one.
    pub fn of(s: &Screen, usual: &str) -> Self {
        let theme = find(&s.theme).or_else(|| find(usual)).unwrap_or(&ALL[0]);
        let mut colors = theme.colors.map(Rgb::hex);
        for (role, name) in Role::ALL {
            if let Some(c) = s.colors.get(name) {
                colors[role as usize] = *c;
            }
        }
        Self { theme, colors }
    }
    pub fn role(&self, r: Role) -> Rgb {
        self.colors[r as usize]
    }
    pub fn rgb(&self, p: Paint) -> Rgb {
        p.color.map_or_else(|own| own, |r| self.role(r))
    }
    pub fn color(&self, p: Paint, alpha: f32) -> Color32 {
        let Rgb([r, g, b]) = self.rgb(p);
        Color32::from_rgba_unmultiplied(
            r,
            g,
            b,
            (p.solid as f32 * 2.55 * alpha.clamp(0.0, 1.0)).round() as u8,
        )
    }
    pub fn panel(&self) -> Paint {
        Paint::role(Role::Panel).with(self.theme.solid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_graphics_style_has_a_theme() {
        for s in crate::look::built_in() {
            assert_eq!(
                ALL.iter().filter(|t| t.fits.contains(&s.name)).count(),
                1,
                "{}",
                s.name
            );
        }
    }

    /// Words have to be readable on what they stand on, in every theme.
    #[test]
    fn letters_stand_out() {
        let light = |v: Rgb| v.linear().dot(glam::Vec3::new(0.2126, 0.7152, 0.0722)) + 0.05;
        for t in ALL {
            let s = Skin::of(
                &Screen {
                    theme: t.name.into(),
                    ..Default::default()
                },
                "",
            );
            for (a, b, least) in [
                (Role::Ink, Role::Panel, 7.0),
                (Role::Muted, Role::Panel, 3.4),
                (Role::OnAccent, Role::Accent, 3.4),
                (Role::Ink, Role::Field, 6.0),
            ] {
                let (a1, b1) = (light(s.role(a)), light(s.role(b)));
                let ratio = a1.max(b1) / a1.min(b1);
                assert!(
                    ratio >= least,
                    "{}: {a:?} on {b:?} is only {ratio:.1}",
                    t.name
                );
            }
            for f in [t.title, t.font] {
                assert!(super::super::paint::FONTS.iter().any(|x| x.0 == f), "{f}");
            }
        }
    }
}

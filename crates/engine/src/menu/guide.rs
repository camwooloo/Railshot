//! What AI tools read before they make a menu or a display.

use super::{Do, paint, theme};

pub fn guide() -> String {
    let themes: String = theme::ALL.iter().map(|t| format!("  {:<9}{}. For the graphics styles {}\n", t.name, t.about, t.fits.join(", "))).collect();
    let fonts: String = paint::FONTS.iter().map(|f| f.0).collect::<Vec<_>>().join(", ");
    let does: String = Do::ALL.iter().map(|(w, l, a)| format!("  {:<9}{l}{}\n", w, if a.is_empty() { String::new() } else { format!(" (behind it: {a})") })).collect();
    GUIDE.replace("{themes}", &themes).replace("{fonts}", &fonts).replace("{does}", &does).replace("{icons}", &paint::icon_names())
}

const GUIDE: &str = r##"A screen is a menu (title, pause, settings, inventory, shop) or a display over the game (health, points, hints).
It is saved as menus/NAME.json. The quickest way to a good one: read_menu of the ready one that is closest (list_menus shows them),
then change_menu, which makes a changed copy in the project, or write_menu for a whole new one. picture_of_menu shows it at once.

THE SCENE  decides what is there: change_scene with {"op": "scene", "menus": {"show": ["title", "hud-action"], "pause": "pause", "theme": "ember"}}
  show: there from the start, displays and a title screen. pause: what Escape and Start open, "none" for nothing.
  theme: for all screens that don't choose one. Ready-made and working in every game: title, pause, settings, controls, saves, credits.
  Every screen works with mouse, keys and gamepad by itself. Nothing has to be done for that.

A SCREEN   {"about": "...", "menu": true, "pauses": true, "behind": "back/60", "enter": "grow", "elements": [...]}
  menu: takes the mouse and keys. Without it, it is a display.  pauses: the game stands still.  alone: hides displays meanwhile.
  theme, and colors to change some of its colours: {"accent": "#40e0ff"}.  behind, behind_to: a colour over the game, from top to bottom.
  picture: behind everything, a file from the project's pictures folder.  enter: none, fade, rise, slide or grow, in so many seconds.
  back: what Escape and B do, ["back"] if left out, [] for a screen that must be answered.
  values: what values are at first in a game, such as {"health": 100}.  examples: values for pictures and the designer alone, such as
  {"health": 64, "boss": "Old Bark"}, so that everything can be seen. Give good ones for all that scripts set.

THEMES
{themes}
COLOURS  are roles of the theme, so that a change of theme changes all: ink and muted for words, panel, field, line, accent, on_accent
  (words on accent), good, bad, back. Put /60 behind one to let 60% of it cover what is behind. "#ff8800" and "#ff8800/50" also work.

ELEMENTS   {"id": "play", "kind": "button", "in": "list", "text": "Play", "do": ["close"]}. Later ones are in front of earlier ones.
  box       a panel or an invisible holder. style "main" is the panel of the theme, "quiet" a darker field, without one it can't be seen
  text      words, with {values} in them        picture   a picture or an icon
  button    style "main" for the most important one, "quiet" for lesser ones, "bare" for only what you set. May hold other elements
  bar       how much there is: value, max, color, fade_to. parts: 5 cuts it in pieces. With a picture it is hearts: "picture": "icon:heart"
  ring      the same as a circle, for waiting times and levels, with text or a picture inside
  slider    value, min, max, step               switch    value, yes or no
  choice    value and options: ["easy=Easy", "hard=Hard"]                input     words that the player types, max is how many
  key       shows the key of an action: action "use". It follows the player's own keys, and the gamepad when that is in use
  badge     a rank or medal that plays its own animation: "picture": "rank-gold", or "rank-{rank}" to play whenever that changes. value plays it
            again too. play: shown, change or never. list_badges and badge_guide tell the rest
  map       marks at places, for maps and radars. value: a list such as {{x=0.2, y=0.7, color="#40e0ff", size=12, icon="star", turn=90}}, with x and y
            from 0 to 1, right and down. Without an icon it is a dot, and with to_x and to_y a line as thick as size. color may be a role. fill, line, shape and picture are what lies under them.
            For things that move, set NAME_area once to [x, z, size] (the corner and size of the land in metres, a fourth value true turns it around for the other side) and give marks
            object=o.id or player=true instead of x and y: they go along with it 30 times a second and the script sends the list only when something else changes. text writes a letter into a
            mark, line is its edge, points is a shape of its own, and view=true draws what the camera sees. "picture": "map:land" is the land of the scene from above, painted by itself

PLACES     The screen is 1080 units high and at least 1920 wide. It grows with the window.
  at        top_left, top, top_right, left, center, right, bottom_left, bottom or bottom_right: what it holds on to, inside of what it lies in
  x, y      how far it is from there, always inwards from an edge. From the middle, right and down are above 0
  w, h      leave them out for what fits by itself: words, buttons, and boxes around what is in them
  stretch   width, height or both: as long as what it lies in, with x and y left free at both ends
  flow      column, row or grid puts what is inside in order, with gap between and pad around. Then `at` only says on which side
            of the line something is, and stretch lets it take the room that is left. columns is for grid, align moves all to the
            middle or right. scroll: true lets the player scroll what doesn't fit
  each      "items" repeats what is inside for every entry of that list. Inside, {name} is the field of the entry, and {index} its number.
            least: 24 fills up with empty places, where {item} is nothing

LOOK       size, weight (400 to 700), align, wrap, outline (a dark edge, for words right in front of the game), font: "title" for that
           of the theme's titles, or one of {fonts}, or a file from the project's fonts folder
           color (words, icons, the full part of a bar), fill, fade_to with turn (in degrees), line, line_width, shape (round, cut, slant,
           arrow, brush, oval), corner, shadow, glow, opacity. Leave them out where you can: the theme knows what fits together.
           color_from: the name of a value with a colour such as "#ff8800", for teams and rarities. It stands in for color, line and fill where the part has them
           picture: a file in the project's pictures folder by its name, or "icon:NAME". fit: contain, cover, stretch
           moves: pulse, float, blink or shine. Use it for one thing on a screen at most
  Icons: {icons}

VALUES     A script gives them: menu.set("health", 80). Then {health} shows it, {health:0} without decimals, :1 :2 with some, {time:time} as 1:15,
           {part:percent}, {name:upper}, {boss.life} a field of a table. {key:jump} is the key of an action.
  if        only there while this is true: "has_key", "!has_key", "health < 30", "mode = fight", "coins >= price", with and, or
  needs     pale and can't be pressed unless this is true. For shops
  "setting:volume", "setting:music_volume", "setting:quality", "setting:upscale", "setting:full_screen", "setting:mouse_speed",
  "setting:stick_speed", "setting:invert_look" and "setting:rumble" are the player's settings. They work and are kept by themselves.

WHAT A PRESS DOES   do: ["close", "send start_wave"], one after the other
{does}  Every press also sends the message "press" to scripts, and every change by the player "changed". See MENUS in script_guide.

WHAT MAKES A SCREEN GOOD
  One thing stands out: a single main button, one big number. Keep the middle of the picture free in a display, and use corners.
  Leave at least 40 units to the edge. Words on a display are 24 or larger. Few colours, and accent only for what matters.
  Show as little as possible: hide with `if` what isn't needed now. Use the theme that fits the graphics style.
  Look at it with picture_of_menu, then in the game with take_screenshot {"with_interface": true}, and press through it with press_menu.
"##;

#[cfg(test)]
mod tests {
    #[test]
    fn the_guide_names_everything() {
        let g = super::guide();
        for f in serde_json::to_value(super::super::Element { text: "x".into(), ..Default::default() }).unwrap().as_object().unwrap().keys() {
            assert!(g.contains(f.as_str()), "{f}");
        }
        for (k, _) in super::super::Kind::ALL {
            assert!(g.contains(&format!("\n  {}", serde_json::to_value(k).unwrap().as_str().unwrap())) || g.contains(&format!("  {}", serde_json::to_value(k).unwrap().as_str().unwrap())));
        }
        assert!(!g.contains("{themes}") && g.len() < 14_000, "{}", g.len());
    }
}

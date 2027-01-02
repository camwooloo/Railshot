//! What AI tools read before they make a badge.

use super::{Cut, Ease, Finish, What, bake, shape};
use serde_json::json;

fn names<T: serde::Serialize>(all: &[(T, &str)]) -> String {
    all.iter()
        .map(|a| json!(a.0).as_str().unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn guide() -> String {
    GUIDE
        .replace("{shapes}", &shape::NAMES.map(|n| n.0).join(", "))
        .replace("{icons}", &shape::filled_icons().join(", "))
        .replace("{materials}", &bake::MATERIALS.map(|m| m.0).join(", "))
        .replace("{finishes}", &names(Finish::ALL))
        .replace("{cuts}", &names(Cut::ALL))
        .replace("{eases}", &names(Ease::ALL))
        .replace("{dos}", &names(What::ALL))
}

const GUIDE: &str = r##"A badge is a rank, medal, emblem or reward made of layers of metal, gems and glass, which come together on a timeline.
It is saved as badges/NAME.json. The quickest way to a good one: list_badges, read_badge of the closest, then change_badge with
"from" for a copy under a new name. preview_badge shows several moments in one picture, and {"at": "rest"} the finished badge large.

USING ONE
  On a screen: {"kind": "badge", "picture": "rank-gold", "w": 400, "h": 400}. It plays when it appears. With "picture": "rank-{rank}" it plays
  again whenever the script says menu.set("rank", "ruby"). "value": "level" plays it again whenever that value changes.
  play: "shown" (the usual), "change" (rests at first) or "never" (only rests, as in a list). text lies in front of it, such as a level.
  A whole screen for it is ready: menu.show("rank-up", {badge="rank-gold", rank_title="Gold", rank_words="You have reached a new rank"}).
  The screen "ranks" shows all ten ranks. As a plain picture anywhere: "picture": "badge:rank-gold", also on buttons and panels.

A BADGE    {"about": "...", "layers": [...], "moves": [...]}. The field goes from -100 to 100 both ways, the middle is 0, 0, and y goes down.

LAYERS     from the back to the front: {"id": "shield", "shape": "shield", "w": 110, "h": 126, "material": "gold", "depth": 9}
  shape     {shapes}
            or "icon:NAME" for {icons}
            or "path" with path: an outline as in SVG files in the units of the badge, such as "M -40 0 L 0 -50 L 40 0 Z"
  x, y, w, h, turn (degrees). points: corners of a star or polygon, rays, teeth or petals. inner: how deep a star goes in, 0 to 1
  round     round corners. bend: sides curve in (below 0) or out, -1 to 1. hollow: only a frame of this width
  copies    with around: on a circle of that radius, over spread degrees (360 is all around), its middle at start degrees from the top.
            With apart: in a row. mirror: the same on the other side of the badge, for wings and leaves
  material  {materials}. color "#40c0ff" instead makes one from your own colour
  finish    {finishes}. gem has facets, glass lets through what is behind it
  depth     how wide the slope at the edge is. Half the width makes a pointed roof, as on a star. sunk: the slope goes down, for a field inside
  fold      0 to 1: left half darker, right half lighter, like a folded plate. bright: 1 is usual. edge: width of the bright line
  shadow, glow, solid (0 to 1), hidden

MOVES      what happens when: {"layer": "shield", "do": "join", "at": 0.1, "for": 0.45}. Without a layer it is for the whole badge.
  do        {dos}
  Bringing a layer to its place. Before that it is as the move says, so a layer with appear can't be seen until then:
  join      pieces close together from `far` away. cut: {cuts}, count for shards, turn. before: how much is seen of them before, 0 to 1
  appear    fades in from `before`.   arrive  comes from x, y, turn and size (0 grows from nothing)
  shatter   breaks apart and is gone. For losing something, at the end
  Light and the like, which comes and goes:
  flash, glow (power 0 to 3), rings (count, far), sparks (count, far, size, inwards), trace (a light runs along the edge), shine (a band
  of light goes across), shake (for the whole badge), sound (sound: a name from list_sounds)
  ease      {eases}. color: of a light. again: 5 brings a light back every 5 seconds for as long as the badge is there

  The change {"op": "animate", "style": "assemble"} (or pop, grand, calm) writes a whole timeline that fits the layers. Start from it and refine.

WHAT MAKES ONE GOOD
  One clear outline that is known at 64 pixels, then three steps of depth: a dark plate or glass behind, a metal frame, one bright thing in front.
  Two materials and one accent. A sunk dark field between frame and emblem makes the emblem stand out. Put shadow 0.4 to 0.6 on what lies on top.
  Higher ranks get more: wings, rays, a crown, more sparks, a second flash. Keep the family alike, so that they read as one set.
  Time: 1.5 to 2.5 seconds in all. First the parts, dim and apart. Then the hit, all at once: join ends, and flash, glow, rings, sparks and
  sound start at that moment. Small parts follow 0.1 s after each other, trace and shine last. Few things with `again`, since a badge that
  rests costs a game nothing, and one that moves has to be drawn again.
  Look at preview_badge, and check the moment of the hit by itself with {"at": [0.5, 0.55, 0.6, 0.7]}.
"##;

#[cfg(test)]
mod tests {
    use super::super::{Layer, Move};

    #[test]
    fn the_guide_names_everything() {
        let g = super::guide();
        let l = Layer {
            path: "M".into(),
            x: 1.0,
            y: 1.0,
            turn: 1.0,
            points: 3,
            inner: Some(0.5),
            round: 1.0,
            bend: 0.1,
            hollow: 1.0,
            copies: 2,
            around: 1.0,
            spread: Some(1.0),
            start: 1.0,
            apart: 1.0,
            mirror: true,
            color: Some(crate::scene::Rgb([1, 2, 3])),
            finish: super::Finish::Gem,
            sunk: true,
            fold: 1.0,
            bright: Some(1.0),
            shadow: 1.0,
            glow: 1.0,
            solid: Some(1.0),
            hidden: true,
            ..Default::default()
        };
        let m = Move {
            layer: "a".into(),
            long: Some(1.0),
            ease: Some(super::Ease::Even),
            cut: super::Cut::Shards,
            far: Some(1.0),
            count: Some(1),
            size: Some(1.0),
            before: Some(0.0),
            power: Some(1.0),
            inwards: true,
            again: 1.0,
            sound: "a".into(),
            ..Default::default()
        };
        for v in [serde_json::json!(l), serde_json::json!(m)] {
            for f in v.as_object().unwrap().keys() {
                assert!(g.contains(f.as_str()), "{f}");
            }
        }
        for w in [
            "{shapes}",
            "{icons}",
            "{materials}",
            "{finishes}",
            "{cuts}",
            "{eases}",
            "{dos}",
        ] {
            assert!(!g.contains(w));
        }
        assert!(g.len() < 9000, "{}", g.len());
    }
}

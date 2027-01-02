//! Writes what is heard and seen where something touches a surface: steps, bullets in walls and the marks they leave. The particles
//! that the game throws out there are left out: they need programs of its materials.
use super::Writer;
use super::weapon::{Heard, heard, paints};
use crate::assets::materials::Texture;
use crate::weapons::penetration::{BulletForce, WallRules};
use std::fmt::Write;

/// Sounds of one event, and which of them each surface has.
pub struct Surfaces {
    pub sounds: Vec<Heard>,
    pub of: Vec<u8>,
    /// From here on nobody hears it.
    pub far: f32,
}

/// The file `NAME.sounds` of an event.
pub fn write_sounds(s: &Surfaces) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(b"TRV2");
    o.int(s.of.len());
    s.of.iter().for_each(|k| _ = o.int(usize::from(*k)));
    o.int(s.sounds.len());
    s.sounds.iter().for_each(|h| heard(&mut o, h));
    for _ in &s.sounds {
        // how much one play varies from the next, and how loud it is every 250 units
        o.many(&[-1.5f32, 0.5]);
        for k in 0..41 {
            o.one((1.0 - k as f32 * 250.0 / s.far).max(0.0).powf(1.6));
        }
    }
    o.0
}

/// Whose steps the player has when there are no hands to choose from.
const PLAYER: &str = "Wushu";

/// The file `list.txt`: who is heard with which event, apart from the player. `steps`: of the run, the jump and the landing. `walls`: of the first wall, of
/// those after it and of the way out.
pub fn write_list(who: &[&str], steps: [&str; 3], walls: [&str; 3]) -> String {
    let mut t = String::from("TRV3\npace\t0.31\nlanding\t100\npath\t0 0.25 0.45 0.6 0.75 0.85 1\n");
    // the air takes the highs, and walls much more of them
    let _ = writeln!(
        t,
        "rule\tall\t0 3 6 9 12 15 18 21 24 27 30 33\t18000 3200 1400\t18000 4000 2200\t0 -6 -12"
    );
    let _ = writeln!(t, "muffled\tshot\t0");
    for event in steps {
        let _ = writeln!(t, "muffled\t{event}\t0");
    }
    for who in who.iter().chain(&[PLAYER]) {
        for (moment, event) in ["run", "jump", "land"].iter().zip(steps) {
            let _ = writeln!(t, "agent\t{who}\t{moment}\t{event}");
        }
    }
    for (category, k) in [(0, 0), (3, 0), (4, 1), (5, 1), (6, 2)] {
        let _ = writeln!(t, "impact\t{category}\thit\t{}", walls[k]);
    }
    t
}

/// What a bullet of some size, or a knife, leaves on a surface.
pub struct MarkOn {
    /// 0 to 2 by the size of the bullet, 3 where it stops, 4 and 5 on walls after the first, 6 where it comes out, 10 to 13 for knives.
    pub category: i32,
    pub surface: i32,
    /// Color and how much of it covers the wall.
    pub texture: usize,
    /// Of half its side.
    pub size: f32,
    /// Degrees, and how much more by luck.
    pub turn: [f32; 2],
    pub lasts: f32,
}

/// The file `Impacts.fx`. `weapons`: the size of their bullets, and what these do to walls.
pub fn write_impacts(
    textures: &[Texture],
    weapons: &[(&str, i32, BulletForce)],
    walls: &WallRules,
    marks: &[MarkOn],
) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(b"TRIA");
    paints(&mut o, textures, &[]);
    // no particles
    (0..6).for_each(|_| _ = o.int(0));
    o.int(weapons.len());
    for (name, category, force) in weapons {
        o.text(name).one(*category);
        o.many(&[force.range, force.strength]);
    }
    o.list(&walls.resists);
    o.int(walls.left.len());
    walls.left.iter().for_each(|(x, y)| _ = o.many(&[*x, *y]));
    o.int(marks.len());
    for m in marks {
        o.many(&[m.category, m.surface]).int(0);
        // 1: it covers what is behind it
        o.int(m.texture).int(1);
        let [turn, luck] = m.turn;
        o.many(&[m.size, 4.0, m.lasts, 0.0, 1.5, turn, luck, 0.0, 0.0, 1.0]);
        o.int(0).flag(false);
    }
    // no darts, no skins, no knives of their own, no hits of bodies
    (0..4).for_each(|_| _ = o.int(0));
    o.int(0).int(0);
    o.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::surfaces::SurfaceSounds;
    use crate::player::footsteps::Foot;
    use crate::weapons::penetration::TouchKind;

    #[test]
    fn steps_and_walls_are_read_back() {
        let d = std::env::temp_dir().join(format!("valengine-hits-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let one = |name: &str| Heard {
            name: name.into(),
            gain: 1.0,
            versions: vec![vec![0; 200]; 2],
        };
        let s = Surfaces {
            sounds: vec![one("a"), one("b")],
            of: vec![0, 0, 1],
            far: 5000.0,
        };
        for n in ["r", "j", "l", "r.enemy", "w", "n", "o"] {
            std::fs::write(d.join(format!("{n}.sounds")), write_sounds(&s)).unwrap();
        }
        let list = write_list(&["me", "it"], ["r", "j", "l"], ["w", "n", "o"]);
        std::fs::write(d.join("list.txt"), list).unwrap();
        let mut all = SurfaceSounds::default();
        assert!(all.open(&d));
        assert!((all.pace, all.landing) == (0.31, 100.0));
        all.use_agent(PLAYER);
        all.expect("it");
        all.played = Some(String::new());
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            all.update();
            all.played = Some(String::new());
            all.step(&mut (), Foot::Run, 2, "");
            all.step_of(&mut (), "it", Foot::Run, 1, 900.0, 0.0, 100.0);
            all.impact(&mut (), TouchKind::First, 1, 900.0, 0.0);
            if all.played.as_ref().is_some_and(|p| p.lines().count() == 3) {
                break;
            }
        }
        let played = all.played.take().unwrap();
        assert_eq!(
            played,
            "agent run 2 r\nagent run 1 r.enemy\nimpact hit 1 w\n"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// The file of `abilities::own_view`. Each sound with how far away nobody hears it any more.
pub fn write_abilities(sounds: &[(Heard, f32)]) -> Vec<u8> {
    let mut o = Writer::default();
    o.many(b"TRO1").int(sounds.len());
    sounds.iter().for_each(|(h, _)| heard(&mut o, h));
    for (_, far) in sounds {
        o.many(&[-1.0f32, 0.5]);
        for k in 0..41 {
            o.one((1.0 - k as f32 * 250.0 / far).max(0.0).powf(1.6));
        }
    }
    o.0
}

//! What is heard and seen where something touches a surface in the tactical shooter: steps, jumps, landings, bullets and the marks they leave.

use super::{GUNS, KNIFE};
use glam::{Vec2, Vec3, vec2, vec3};
use image::{Rgba, RgbaImage};
use valengine::make::hits::{MarkOn, Surfaces, write_abilities, write_impacts, write_list, write_sounds};
use valengine::make::map::picture;
use valengine::make::pack::packed;
use valengine::make::weapon::Heard;
use valengine::weapons::penetration::{BulletForce, WallRules};

/// As the kinds are counted below: stone, metal, wood and earth. Those of the game without one of these are like stone.
const KINDS: usize = 4;
const SURFACES: [i32; KINDS] = [1, 5, 6, 3];

fn kinds() -> Vec<u8> {
    (0..16)
        .map(|s| SURFACES.iter().position(|q| *q == s).unwrap_or(0) as u8)
        .collect()
}

/// A sound of the studio, or with a `:` in front one of those that every game has.
pub fn taken(
    name: &str,
    versions: u32,
    sound: &dyn Fn(&str, u32) -> Result<Vec<Vec<i16>>, String>,
) -> Result<Vec<Vec<i16>>, String> {
    let Some(name) = name.strip_prefix(':') else {
        return sound(name, versions);
    };
    (0..versions)
        .map(|v| {
            let all =
                crate::sound::make(name, v).ok_or_else(|| format!("there is no sound '{name}'"))?;
            Ok(all
                .iter()
                .flatten()
                .map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
                .collect())
        })
        .collect()
}

/// The files of the folder `surfaces`.
pub fn surfaces(
    sound: &dyn Fn(&str, u32) -> Result<Vec<Vec<i16>>, String>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = vec![];
    // The name, how loud it is, from how far it is heard, and the sound on each kind of surface.
    let walls = ["bullet-hit", "bullet-metal", "bullet-wood", "bullet-dirt"];
    for (name, gain, far, of) in [
        (
            "step",
            0.34,
            4500.0,
            ["boots-stone", "boots-metal", "boots-wood", "boots-grass"],
        ),
        (
            "step.enemy",
            0.75,
            4500.0,
            ["boots-stone", "boots-metal", "boots-wood", "boots-grass"],
        ),
        ("jump", 0.25, 3000.0, ["boots-jump"; KINDS]),
        ("jump.enemy", 0.4, 3000.0, ["boots-jump"; KINDS]),
        (
            "land",
            0.45,
            5000.0,
            ["boots-land-stone", "boots-land-metal", "boots-land-wood", "boots-land-grass"],
        ),
        (
            "land.enemy",
            0.85,
            5000.0,
            ["boots-land-stone", "boots-land-metal", "boots-land-wood", "boots-land-grass"],
        ),
        ("wall", 0.55, 4000.0, walls),
        ("wall-next", 0.35, 4000.0, walls),
        ("wall-out", 0.25, 4000.0, walls),
    ] {
        let sounds = of
            .iter()
            .map(|n| {
                Ok(Heard {
                    name: n.trim_start_matches(':').into(),
                    gain,
                    versions: taken(n, if name.starts_with("step") { 5 } else { 3 }, sound)?,
                })
            })
            .collect::<Result<_, String>>()?;
        files.push((
            format!("{name}.sounds"),
            write_sounds(&Surfaces {
                sounds,
                of: kinds(),
                far,
            }),
        ));
    }
    let who: Vec<&str> = super::crowd::CREW.iter().map(|c| c.1).collect();
    files.push((
        "list.txt".into(),
        write_list(
            &who,
            ["step", "jump", "land"],
            ["wall", "wall-next", "wall-out"],
        )
        .into_bytes(),
    ));
    Ok(files)
}

/// The sounds of our own abilities: the name of each, what is heard, how loud and how far.
pub fn abilities(
    sound: &dyn Fn(&str, u32) -> Result<Vec<Vec<i16>>, String>,
) -> Result<Vec<u8>, String> {
    let all = [
        ("throw", "knife-swing", 0.35, 2500.0, 3),
        ("bounce", ":land/metal", 0.3, 3000.0, 3),
        ("pop", "smoke-pop", 0.75, 5000.0, 2),
        ("heal", ":heal", 0.5, 3000.0, 1),
        ("dash", "dash", 0.7, 4000.0, 3),
        ("beep", "charge-beep", 0.5, 4000.0, 1),
        ("boom", "explosion", 1.0, 9000.0, 2),
        ("ready", ":hover", 0.3, 1000.0, 1),
        ("ultimate", "ui-confirm", 0.55, 1000.0, 1),
    ]
    .into_iter()
    .map(|(name, of, gain, far, versions)| {
        let versions = taken(of, versions, sound)?;
        let name = name.into();
        Ok((
            Heard {
                name,
                gain,
                versions,
            },
            far,
        ))
    })
    .collect::<Result<Vec<_>, String>>()?;
    Ok(write_abilities(&all))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// From 0 to 1, without jumps.
fn noise(p: Vec2, seed: u32) -> f32 {
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let luck = |x: f32, y: f32| {
        let n = ((c.x + x) as i32 as u32).wrapping_mul(0x8da6_b343)
            ^ ((c.y + y) as i32 as u32).wrapping_mul(0xd816_3841)
            ^ seed.wrapping_mul(0xcb1a_b31f);
        let n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
        ((n ^ n >> 12) & 0xffff) as f32 / 65535.0
    };
    let (a, b) = (
        luck(0.0, 0.0) * (1.0 - f.x) + luck(1.0, 0.0) * f.x,
        luck(0.0, 1.0) * (1.0 - f.x) + luck(1.0, 1.0) * f.x,
    );
    a * (1.0 - f.y) + b * f.y
}

/// A picture from a colour and how much it covers, at places from -1 to 1.
fn paint(at: impl Fn(Vec2) -> (Vec3, f32)) -> RgbaImage {
    const WIDE: u32 = 128;
    RgbaImage::from_fn(WIDE, WIDE, |x, y| {
        let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / WIDE as f32 * 2.0 - 1.0;
        let (c, a) = at(p);
        // Nothing reaches the rim, where the picture ends.
        let a = a * smooth(1.0, 0.86, p.abs().max_element());
        let c = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0)
            .to_array()
            .map(|v| v as u8);
        Rgba([c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8])
    })
}

/// A hole with a rim. `rim`: its colour and how wide it is, `grain` stretches it along X, and `dirt` is what lies around it.
fn hole(rim: Vec3, wide: f32, grain: f32, dirt: (Vec3, f32), seed: u32) -> RgbaImage {
    paint(|p| {
        let q = vec2(p.x / grain, p.y);
        let way = q.normalize_or_zero();
        // The edges are broken, each corner of them by itself.
        let rough = noise(way * 2.6 + 7.0, seed) * 0.6 + noise(way * 7.0 + 3.0, seed + 1) * 0.4;
        let r = q.length();
        let edge = wide * (0.62 + rough * 0.76);
        let inside = 0.15 + 0.05 * rough;
        // Light falls from above on the lower lip of it.
        let lit = 0.78
            + 0.3 * (q.y / edge.max(0.01)).clamp(-1.0, 1.0)
            + 0.16 * (noise(p * 11.0, seed + 2) - 0.5);
        let ring = smooth(edge, edge - 0.05, r);
        let dark = smooth(inside + 0.05, inside - 0.04, r);
        let around =
            dirt.1 * smooth(0.95, 0.2, p.length()) * (0.4 + 1.2 * noise(p * 4.0, seed + 3));
        let color = dirt.0.lerp(rim * lit, ring).lerp(Vec3::splat(0.035), dark);
        (color, around.max(ring * 0.96).max(dark))
    })
}

/// A cut along X.
fn cut(seed: u32) -> RgbaImage {
    paint(|p| {
        let wide = 0.055
            * (1.0 - p.x * p.x * 1.15).max(0.0).sqrt()
            * (0.7 + 0.6 * noise(vec2(p.x * 6.0, 1.0), seed));
        let y = p.y + 0.05 * (p.x * 2.0 + seed as f32).sin();
        if wide < 0.004 {
            return (Vec3::ZERO, 0.0);
        }
        let core = smooth(wide, wide * 0.3, y.abs());
        let lip = smooth(wide * 2.4, wide, y.abs());
        let c = vec3(0.72, 0.69, 0.64).lerp(Vec3::splat(0.07), core);
        (c, (lip * 0.7).max(core))
    })
}

/// One for each kind of surface, and two of knives.
fn pictures() -> [RgbaImage; 6] {
    [
        hole(
            vec3(0.80, 0.77, 0.71),
            0.44,
            1.0,
            (vec3(0.30, 0.28, 0.25), 0.22),
            11,
        ),
        hole(
            vec3(0.74, 0.76, 0.79),
            0.27,
            1.0,
            (vec3(0.07, 0.07, 0.08), 0.5),
            23,
        ),
        hole(
            vec3(0.74, 0.55, 0.34),
            0.30,
            1.7,
            (vec3(0.20, 0.13, 0.08), 0.3),
            37,
        ),
        hole(
            vec3(0.24, 0.17, 0.10),
            0.5,
            1.0,
            (vec3(0.17, 0.12, 0.07), 0.5),
            41,
        ),
        cut(5),
        cut(9),
    ]
}

/// The file with the marks, and with what walls do to bullets.
pub fn impacts() -> Vec<u8> {
    let textures: Vec<_> = pictures()
        .iter()
        .map(|p| packed(picture(p.width(), p.height(), true, p)))
        .collect();
    let weapons: Vec<_> = GUNS
        .iter()
        .map(|g| {
            let (size, range, strength) = match g.name {
                "Pistol" | "Autopistol" | "SMG" => (0, 0.75, 0.9),
                "Shotgun" => (0, 0.5, 0.8),
                "Revolver" | "Marksman" => (2, 1.6, 1.05),
                "Sniper" => (2, 2.6, 1.15),
                "Machinegun" => (1, 2.0, 1.05),
                _ => (1, 1.15, 1.0),
            };
            (g.name, size, BulletForce { range, strength })
        })
        .chain([(KNIFE, 0, BulletForce::default())])
        .collect();
    let mut marks = vec![];
    for (kind, surface) in SURFACES.into_iter().enumerate() {
        // Where it stops, the first wall has a mark by the size of the bullet too, so that one is left out.
        for (category, size) in [(0, 7.0), (1, 9.0), (2, 13.0), (4, 9.0), (5, 9.0), (6, 11.0)] {
            // Wood splits along its boards, which lie.
            let turn = if kind == 2 { [0.0, 8.0] } else { [0.0, 180.0] };
            marks.push(MarkOn {
                category,
                surface,
                texture: kind,
                size,
                turn,
                lasts: 15.0,
            });
        }
    }
    for (category, turn) in [(10, -24.0), (11, 24.0), (12, 8.0), (13, 68.0)] {
        for k in 0..2 {
            marks.push(MarkOn {
                category,
                surface: 1 + k,
                texture: 4 + k as usize,
                size: 17.0,
                turn: [turn, 0.0],
                lasts: 15.0,
            });
        }
    }
    // What a centimetre takes from a bullet that has 100. Boards and sheets let it through, walls of houses stop it.
    let mut resists = vec![3.2; 16];
    for (surface, r) in SURFACES.into_iter().zip([3.2, 2.2, 0.9, 4.0]) {
        resists[surface as usize] = r;
    }
    let walls = WallRules {
        resists,
        left: vec![(0.0, 1.0), (15.0, 0.85), (50.0, 0.55), (100.0, 0.25)],
    };
    write_impacts(&textures, &weapons, &walls, &marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `HIT_PICTURES=folder cargo test -p railshot marks_look` also writes the pictures.
    #[test]
    fn marks_look_like_marks() {
        for (k, p) in pictures().iter().enumerate() {
            assert!(
                (0..128).any(|y| p.get_pixel(64, y)[3] > 200) && p.get_pixel(0, 64)[3] == 0,
                "{k}"
            );
            if let Ok(f) = std::env::var("HIT_PICTURES") {
                p.save(format!("{f}/mark-{k}.png")).unwrap();
            }
        }
        assert_eq!(&impacts()[..4], b"TRIA");
    }

    #[test]
    fn every_surface_is_heard() {
        let files = surfaces(&|_, n| Ok(vec![vec![0; 64]; n as usize])).unwrap();
        assert_eq!(files.len(), 10);
        let mut all = valengine::audio::surfaces::SurfaceSounds::default();
        let d = std::env::temp_dir().join(format!("railshot-hits-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        files
            .iter()
            .for_each(|(n, b)| std::fs::write(d.join(n), b).unwrap());
        assert!(all.open(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

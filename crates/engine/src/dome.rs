//! Pictures of a whole sky (HDRI) that light a scene and show in everything that shines. They lie in the project's `skies`
//! folder as panoramas twice as wide as high. One more, a photo studio, is made here.

use glam::Vec3;
use image::{DynamicImage, Rgb32FImage, imageops::FilterType};
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "skies";
pub const STUDIO: &str = "studio";
const KINDS: [&str; 4] = ["hdr", "png", "jpg", "jpeg"];
/// Wider pictures are made smaller. Nobody would see the difference behind a game.
const WIDEST: u32 = 4096;
/// Brighter than this is the sun itself, which would only give spots of stray light.
const BRIGHTEST: f32 = 400.0;

pub struct Dome {
    pub size: [u32; 2],
    /// Three numbers with a shared exponent for each point, as `Rgb9e5Ufloat` wants them.
    pub points: Vec<u32>,
    /// The mean colour overhead, near the horizon and below it, for haze and wide land.
    pub means: [Vec3; 3],
}

/// The names to choose from.
pub fn names(root: &Path) -> Vec<String> {
    let files = std::fs::read_dir(root.join(FOLDER)).into_iter().flatten().flatten().map(|f| f.path());
    let mut all: Vec<String> = files.filter(|p| is_sky(p)).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect();
    all.sort();
    all.dedup();
    all.insert(0, STUDIO.into());
    all
}

fn is_sky(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn file(root: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(root.join(FOLDER)).ok()?.flatten().map(|f| f.path()).find(|p| is_sky(p) && p.file_stem().is_some_and(|s| s == name))
}

/// Copy a picture into the project. Returns its name there.
pub fn bring(root: &Path, from: &Path) -> Result<String, String> {
    if !is_sky(from) {
        return Err("a sky picture is an .hdr, .png or .jpg panorama, twice as wide as high. Save .exr files as .hdr first".into());
    }
    read(from)?;
    let stem = from.file_stem().and_then(|s| s.to_str()).ok_or("the file has no name")?;
    let name: String = stem.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect();
    let name = if name == STUDIO { "studio-2".into() } else { name };
    let folder = root.join(FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let kind = from.extension().and_then(|e| e.to_str()).unwrap_or("hdr").to_lowercase();
    let to = folder.join(format!("{name}.{kind}"));
    if to != from {
        // Two files of one name would leave it open which of them is meant.
        if let Some(old) = file(root, &name) {
            return Err(format!("the project already has a sky '{name}' ({}). Rename the new one first", old.file_name().unwrap_or_default().to_string_lossy()));
        }
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    }
    Ok(name)
}

pub fn check(root: &Path, name: &str) -> Result<(), String> {
    if name.is_empty() || name == STUDIO || file(root, name).is_some() {
        return Ok(());
    }
    Err(format!("there is no sky picture '{name}'. There are: {}. Put an .hdr panorama in the project's skies folder, or give the path of one", names(root).join(", ")))
}

pub fn load(root: &Path, name: &str) -> Result<Dome, String> {
    if name == STUDIO {
        return Ok(Dome::new(&studio()));
    }
    check(root, name)?;
    Ok(Dome::new(&read(&file(root, name).ok_or("the sky picture is gone")?)?))
}

fn read(path: &Path) -> Result<Rgb32FImage, String> {
    let show = |e: String| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
    let picture = image::open(path).map_err(|e| show(e.to_string()))?;
    let (w, h) = (picture.width(), picture.height());
    if w < 16 || h < 8 || (w as f32 / h as f32 - 2.0).abs() > 0.1 {
        return Err(show(format!("is {w} x {h}, but a picture of the whole sky is twice as wide as high")));
    }
    // Ordinary pictures are kept as the eye sees them, those with real light as it is.
    let plain = !matches!(picture, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_));
    let mut light = picture.into_rgb32f();
    if plain {
        light.iter_mut().for_each(|v| *v = v.powf(2.2));
    }
    Ok(if w > WIDEST { image::imageops::resize(&light, WIDEST, WIDEST / 2, FilterType::Triangle) } else { light })
}

/// A dark room with three large soft lamps, as for photos of cars and watches.
fn studio() -> Rgb32FImage {
    let lamps = [(-55f32, 38f32, 34f32, 22f32, 7.0), (70.0, 30.0, 16.0, 34.0, 4.0), (180.0, 55.0, 60.0, 9.0, 5.0)];
    Rgb32FImage::from_fn(1024, 512, |x, y| {
        let (turn, up) = (x as f32 / 1024.0 * 360.0 - 180.0, 90.0 - y as f32 / 512.0 * 180.0);
        let mut c = Vec3::splat(0.16 + 0.30 * (up / 90.0).max(0.0) + 0.05 * (1.0 - (up / 30.0).abs()).max(0.0));
        if up < 0.0 {
            c = Vec3::splat(0.13) * (1.0 + 0.5 * up / 90.0);
        }
        for (i, (at, high, wide, tall, power)) in lamps.into_iter().enumerate() {
            let across = (turn - at + 540.0).rem_euclid(360.0) - 180.0;
            let d = ((across.abs() - wide) * up.to_radians().cos()).max((up - high).abs() - tall);
            let warm = if i == 1 { Vec3::new(0.86, 0.95, 1.1) } else { Vec3::new(1.05, 1.0, 0.94) };
            c = c.lerp(warm * power, (0.5 - d / 3.0).clamp(0.0, 1.0));
        }
        image::Rgb(c.to_array())
    })
}

impl Dome {
    fn new(light: &Rgb32FImage) -> Self {
        let (w, h) = light.dimensions();
        let (mut sums, mut counts) = ([Vec3::ZERO; 3], [0.0f32; 3]);
        let points = light.enumerate_pixels().map(|(_, y, p)| {
            let c = Vec3::from(p.0).map(|v| if v.is_finite() { v.clamp(0.0, BRIGHTEST) } else { 0.0 });
            let up = 90.0 - (y as f32 + 0.5) / h as f32 * 180.0;
            let part = if up < -4.0 { 2 } else if up < 14.0 { 1 } else { 0 };
            // Rows near the top are drawn out, so they count less. The sun is left out of the mean.
            let weight = up.to_radians().cos();
            sums[part] += c.min(Vec3::splat(8.0)) * weight;
            counts[part] += weight;
            packed(c)
        }).collect();
        Self { size: [w, h], points, means: std::array::from_fn(|i| sums[i] / counts[i].max(1e-6)) }
    }
}

fn packed(c: Vec3) -> u32 {
    let most = c.max_element();
    if most <= 0.0 {
        return 0;
    }
    let mut e = (most.log2().floor() as i32 + 1).max(-15);
    if (most / 2f32.powi(e - 9)).round() >= 512.0 {
        e += 1;
    }
    let p = (c / 2f32.powi(e - 9)).round().min(Vec3::splat(511.0)).as_uvec3();
    p.x | p.y << 9 | p.z << 18 | ((e + 15) as u32) << 27
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpacked(v: u32) -> Vec3 {
        Vec3::new((v & 511) as f32, (v >> 9 & 511) as f32, (v >> 18 & 511) as f32) * 2f32.powi((v >> 27) as i32 - 24)
    }

    #[test]
    fn light_survives_packing() {
        for c in [Vec3::new(0.2, 0.4, 0.9), Vec3::splat(1.0), Vec3::new(399.9, 3.0, 0.0), Vec3::new(0.001, 0.002, 0.0005), Vec3::new(0.99999, 0.5, 0.25)] {
            assert!((unpacked(packed(c)) - c).abs().max_element() <= c.max_element() * 0.003, "{c}");
        }
        assert_eq!(packed(Vec3::ZERO), 0);
    }

    #[test]
    fn pictures_come_into_the_project() {
        let root = std::env::temp_dir().join(format!("railshot-skies-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("Blue Hour.hdr");
        Rgb32FImage::from_fn(64, 32, |_, y| image::Rgb(if y < 16 { [0.1, 0.3, 2.0] } else { [0.2, 0.1, 0.05] })).save(&file).unwrap();
        assert_eq!(bring(&root, &file).unwrap(), "blue-hour");
        assert_eq!(names(&root), ["studio", "blue-hour"]);
        let d = load(&root, "blue-hour").unwrap();
        assert!((d.means[0] - Vec3::new(0.1, 0.3, 2.0)).length() < 0.05 && d.means[2].x > d.means[2].z);
        assert!(bring(&root, &file).unwrap_err().contains("already"));
        assert!(check(&root, "nowhere").unwrap_err().contains("blue-hour"));
        Rgb32FImage::new(64, 64).save(root.join("square.hdr")).unwrap();
        assert!(bring(&root, &root.join("square.hdr")).unwrap_err().contains("twice as wide"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}

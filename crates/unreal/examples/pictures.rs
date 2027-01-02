//! Reads every picture and material of a packaged game: `--example pictures -- GAME USMAP VERSION [FOLDER]`. Into the folder it writes small TGA files.
use railshot_unreal::{package::Version, project::Project, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let mut why: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let (mut kinds, mut good) = (BTreeMap::<String, usize>::new(), 0);
    for path in g.packages() {
        let p = g.package(&path)?;
        for i in 0..p.exports.len() {
            let name = p.exports[i].name.clone();
            let class = p.class(&p.exports[i]).to_string();
            let got = match class.as_str() {
                "Texture2D" => g.texture(&p, i).and_then(|t| {
                    *kinds.entry(format!("{} {} {}", t.format, t.kind, t.srgb)).or_default() += 1;
                    let pic = g.picture(&p, &t, if args.len() > 3 { 128 } else { 1024 })?;
                    if let Some(f) = args.get(3) {
                        let mut out = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                        out.extend((pic.width as u16).to_le_bytes());
                        out.extend((pic.height as u16).to_le_bytes());
                        out.extend([24, 32]);
                        out.extend(pic.dots.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0]]));
                        std::fs::write(format!("{f}/{name}.tga"), out).map_err(|e| e.to_string())?;
                    }
                    Ok(())
                }),
                "Material" | "MaterialInstanceConstant" => g.material(&p, i).map(|m| {
                    let look = g.look(&m);
                    if !path.starts_with("Engine/") {
                        println!("{name}: {} numbers, {} colours, {} + {} pictures, {}\n    {look:?}", m.numbers.len(), m.colors.len(), m.pictures.len(), m.others.len(), m.blend);
                    }
                }),
                _ => continue,
            };
            match got {
                Ok(()) => good += 1,
                Err(e) => {
                    let w = why.entry(e).or_default();
                    w.0 += 1;
                    w.1 = format!("{path} {name}");
                }
            }
        }
    }
    println!("{good} read, {kinds:?}");
    for (m, (n, at)) in why {
        println!("{n} x {m} ({at})");
    }
    Ok(())
}

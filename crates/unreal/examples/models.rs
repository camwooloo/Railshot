//! Reads every model of a packaged game: `--example models -- GAME USMAP VERSION [OBJ-FOLDER]`.
use railshot_unreal::{mesh::Mesh, package::Version, project::Project, usmap::Mappings};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = Mappings::read(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)?;
    let (a, b) = args[2].split_once('.').ok_or("5.5")?;
    let mut g = Project::open(args[0].as_ref(), None, maps, Version(a.parse().unwrap(), b.parse().unwrap()))?;
    let mut why: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let (mut objects, mut bad) = (0, 0);
    for path in g.packages() {
        let p = g.package(&path)?;
        for i in 0..p.exports.len() {
            objects += 1;
            let mut note = |m: String, n: &str| {
                let w = why.entry(m).or_default();
                w.0 += 1;
                w.1 = format!("{path} {n}");
            };
            let name = &p.exports[i].name;
            if let Err(e) = g.read(&p, i) {
                bad += 1;
                note(e.split_once(": ").map_or(e.clone(), |x| x.1.into()), name);
                continue;
            }
            let got = match p.class(&p.exports[i]) {
                "StaticMesh" => g.static_mesh(&p, i),
                "SkeletalMesh" => g.skeletal_mesh(&p, i),
                _ => continue,
            };
            match got {
                Ok(m) => show(name, &m),
                Err(e) => note(e, name),
            }
        }
    }
    println!("{objects} objects, {bad} not read");
    for (m, (n, at)) in why {
        println!("{n} x {m} ({at})");
    }
    Ok(())
}

fn show(name: &str, m: &Mesh) {
    let low = m.positions.iter().fold([f32::MAX; 3], |a, p| std::array::from_fn(|i| a[i].min(p[i])));
    let high = m.positions.iter().fold([f32::MIN; 3], |a, p| std::array::from_fn(|i| a[i].max(p[i])));
    // Do triangles face the way their normals say?
    let (mut same, mut other) = (0, 0);
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| m.positions[t[i] as usize]);
        let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
        let n = m.normals[t[0] as usize];
        let d = (u[1] * v[2] - u[2] * v[1]) * n[0] + (u[2] * v[0] - u[0] * v[2]) * n[1] + (u[0] * v[1] - u[1] * v[0]) * n[2];
        if d > 0.0 { same += 1 } else if d < 0.0 { other += 1 }
    }
    let off = m.normals.iter().filter(|n| ((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() - 1.0).abs() > 0.05).count();
    let uv = m.uvs.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
    println!("{name}: {} corners, {} triangles, {} sections, {} bones, {low:.0?} to {high:.0?}, facing {same}/{other}, {off} odd normals, uv to {uv}", m.positions.len(), m.indices.len() / 3, m.sections.len(), m.bones.len());
}

//! What AI tools can do with the tailor: read how it works, look at patterns, and sew, with a picture of the result.

use super::cut::{self, Cut};
use super::{FOLDER, Garment, Kind, Pattern, file, names, open, text};
use crate::character::{Character, PREFIX};
use crate::doc::{Doc, merge};
use crate::editor::stage::{Shot, Stage};
use crate::render::{Image, Renderer};
use crate::world::STEP;
use glam::{Vec2, vec2};
use serde_json::{Map, Value, json};
use std::rc::Rc;

/// The figure that tries a garment on.
const TRIAL: &str = "preview/garment";

pub fn guide() -> String {
    let all = |l: Vec<(&str, &str)>, between: &str| l.iter().map(|(n, a)| format!("{n} ({a})")).collect::<Vec<_>>().join(between);
    let kinds = format!("kind: {}.", all(Kind::ALL.iter().map(|k| (k.1, k.2)).collect(), ", "));
    include_str!("guide.txt").replace("@KINDS", &kinds).replace("@PATTERNS", &all(Pattern::ALL.iter().map(|k| (k.1, k.2)).collect(), ", "))
}

/// One garment in a few words.
fn describe(doc: &Doc, name: &str) -> Value {
    let own = file(&doc.root, name).is_ok_and(|p| p.is_file());
    match open(&doc.root, name) {
        Ok(g) => json!({ "name": name, "about": g.about, "made_in_this_project": own, "pieces": g.pieces.keys().collect::<Vec<_>>(), "fabrics": g.fabrics.iter().map(|(n, f)| (n.clone(), json!({ "kind": f.kind, "color": f.color }))).collect::<Map<_, _>>(), "worn_by": wearers(doc, name) }),
        Err(e) => json!({ "name": name, "error": e }),
    }
}
/// Which characters of the project wear it, without `character/` in front.
fn wearers(doc: &Doc, name: &str) -> Vec<String> {
    let all = std::fs::read_dir(doc.root.join("characters")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json"));
    let wears = |p: &std::path::Path| std::fs::read_to_string(p).ok().and_then(|t| Character::read(&t).ok()).is_some_and(|c| c.outfit.sewn.iter().any(|s| s.name() == name));
    let mut all: Vec<String> = all.filter(|p| wears(p)).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect();
    all.sort();
    all
}

pub fn list(doc: &Doc, args: &Value) -> Result<Value, String> {
    let mut v = json!({ "garments": names(&doc.root).iter().map(|n| describe(doc, n)).collect::<Vec<_>>() });
    if let Some(n) = args["pattern_of"].as_str() {
        v["pattern"] = serde_json::from_str(&text(&doc.root, n)?).map_err(|e| format!("the garment '{n}': {e}"))?;
    }
    Ok(v)
}

/// Write a pattern or change one, sew it, and put it on. An older one with this name stays as it was when something is wrong.
pub fn sew(doc: &mut Doc, args: &Value) -> Result<Value, String> {
    let name = args["name"].as_str().ok_or("'name' is needed")?;
    let path = file(&doc.root, name)?;
    let from = args["start_from"].as_str();
    let mut all: Map<String, Value> = match (&args["garment"], from) {
        (Value::Object(g), _) => g.clone(),
        (Value::Null, f) => serde_json::from_str(&text(&doc.root, f.unwrap_or(name))?).map_err(|e| e.to_string())?,
        _ => return Err("'garment' has to be a whole pattern, as in tailor_guide. To change only a part, use 'change'".into()),
    };
    match &args["change"] {
        Value::Object(c) => merge(&mut all, c),
        Value::Null => {}
        _ => return Err("'change' has to be the parts of the pattern that differ".into()),
    }
    let written = !args["garment"].is_null() || !args["change"].is_null() || from.is_some();
    let all = Value::Object(all);
    let g = Garment::read(&all.to_string())?;
    let (model, hung) = try_on(doc, name, &g)?;
    if written {
        std::fs::create_dir_all(doc.root.join(FOLDER)).and_then(|()| std::fs::write(&path, neat(&all))).map_err(|e| format!("the garment could not be saved: {e}"))?;
    }
    let triangles = model.parts.iter().map(|p| p.triangles as usize).sum::<usize>();
    let library = Rc::make_mut(&mut doc.library);
    library.models.retain(|m| m.0 != TRIAL);
    library.models.push((TRIAL.into(), model));
    doc.assets_revision += 1;

    let on: Vec<String> = match &args["wear_on"] {
        Value::Array(a) => a.iter().filter_map(|v| Some(v.as_str()?.to_string())).collect(),
        Value::String(s) => vec![s.clone()],
        _ => vec![],
    };
    wear(doc, name, &on)?;

    let f = &hung.facts;
    let hundredths = |v: f32| (v as f64 * 100.0).round() / 100.0;
    let mut look: Vec<String> = vec![];
    for (piece, much) in f.tight.iter().filter(|t| t.1 > 25.0) {
        look.push(format!("{piece} is tight: {much:.0} of 100 threads are stretched"));
    }
    for (seam, a, b) in &f.seams {
        let k = a.max(*b) / a.min(*b);
        if k > 1.15 && !seam.contains('\'') {
            look.push(format!("{seam}: {a:.2} m and {b:.2} m, so the longer one is gathered"));
        }
    }
    if f.deep > 0.012 {
        look.push(format!("somewhere it lies {:.0} mm inside the body", f.deep * 1000.0));
    }
    if f.free > 3000 {
        look.push(format!("{} points move, which is a lot. Raise 'fine' for games with many characters", f.free));
    }
    Ok(json!({
        "name": name, "saved_as": format!("{FOLDER}/{name}.json"), "points": f.points, "points_that_move": f.free, "triangles_with_figure": triangles,
        "lowest_point_of": f.lowest.iter().map(|(n, y)| (n.clone(), json!(hundredths(*y)))).collect::<Map<_, _>>(),
        "look_at": look, "worn_by": wearers(doc, name),
    }))
}
/// Short lists in one line, or a pattern would be longer than a page.
fn neat(v: &Value) -> String {
    fn put(v: &Value, deep: usize, out: &mut String) {
        let line = v.to_string();
        let small = match v { Value::Array(a) => a.iter().all(|x| !x.is_object() && !x.is_array()), Value::Object(_) => line.len() < 90, _ => true };
        let space = |n: usize| "  ".repeat(n);
        if small {
            return out.push_str(&line);
        }
        let (open, close) = if v.is_array() { ('[', ']') } else { ('{', '}') };
        out.push(open);
        let all: Vec<(Option<&String>, &Value)> = match v { Value::Array(a) => a.iter().map(|x| (None, x)).collect(), Value::Object(o) => o.iter().map(|(k, x)| (Some(k), x)).collect(), _ => vec![] };
        for (i, (k, x)) in all.iter().enumerate() {
            out.push_str(if i > 0 { ",\n" } else { "\n" });
            out.push_str(&space(deep + 1));
            if let Some(k) = k { out.push_str(&format!("{}: ", json!(k))); }
            put(x, deep + 1, out);
        }
        out.push_str(&format!("\n{}{close}", space(deep)));
    }
    let mut s = String::new();
    put(v, 0, &mut s);
    s + "\n"
}

fn try_on(doc: &Doc, name: &str, g: &Garment) -> Result<(crate::assets::Model, std::sync::Arc<crate::kit::anime::sewn::Hung>), String> {
    let mut c = Character::default();
    c.stance = crate::character::Stance::Relaxed;
    c.hair.style = crate::character::HairStyle::Bun;
    let worn = [(name.to_string(), g.clone())];
    let model = crate::kit::anime::character(&c, &[], &worn)?;
    Ok((model, crate::kit::anime::sewn::laid(&worn)?))
}

/// Those who wear a garment get it as it is now, and so does `on`.
pub fn wear(doc: &mut Doc, name: &str, on: &[String]) -> Result<(), String> {
    let full = |n: &str| format!("{PREFIX}{}", n.strip_prefix(PREFIX).unwrap_or(n));
    for n in on.iter().map(|n| full(n)) {
        let mut c = doc.character(&n)?;
        if c.look != crate::character::Kind::Solid {
            return Err(format!("{n} is not a 3D character of the usual look, so it can't wear real cloth"));
        }
        if !c.outfit.sewn.iter().any(|s| s.name() == name) {
            c.outfit.sewn.push(super::Worn::Name(name.into()));
        }
        // It has to fit before anything is written down.
        let model = c.make_in(&doc.root)?;
        std::fs::create_dir_all(doc.root.join("characters")).map_err(|e| e.to_string())?;
        doc.keep_character(&n, &c)?;
        doc.show_character(&n, model);
    }
    for n in wearers(doc, name).iter().map(|n| full(n)) {
        if !on.iter().any(|o| full(o) == n) && doc.library.find(&n).is_some() {
            let model = doc.character(&n)?.make_in(&doc.root)?;
            doc.show_character(&n, model);
        }
    }
    Ok(())
}
/// The figure of the last picture goes again.
pub fn clear(doc: &mut Doc) {
    Rc::make_mut(&mut doc.library).models.retain(|m| m.0 != TRIAL);
    doc.assets_revision += 1;
}

const TILE: (u32, u32) = (340, 620);

/// The flat pieces, and who wears them from three sides and while walking. The caller has to show the scene again afterwards.
pub fn picture(doc: &mut Doc, r: &mut Renderer, name: &str) -> Result<Image, String> {
    let g = open(&doc.root, name)?;
    let mut stage = Stage::default();
    stage.show(doc, TRIAL, false)?;
    stage.aim(Shot { at: 0.5, tall: 1.14 });
    let models: Vec<_> = doc.library.models.iter().map(|m| &m.1).collect();
    let surfaces: Vec<_> = doc.library.surfaces.iter().map(|m| &m.1).collect();
    r.set_models(&models, &surfaces);
    r.set_pane(Some(TILE));
    r.set_environment(&stage.scene.environment, crate::doc::room(&stage.scene), glam::Vec3::ZERO);
    let (w, h) = (TILE.0 as usize, TILE.1 as usize);
    let views = [(0.0f32, None, 1.6f32), (90.0, None, 0.1), (180.0, None, 0.1), (35.0, Some("Walk"), 1.3)];
    let across = views.len() + 1;
    let mut sheet = Image { width: (w * across) as u32, height: h as u32, rgba: vec![255; w * across * h * 4] };
    flat(&g, &mut sheet, w, h);
    r.hurry();
    let drawn: Result<(), String> = views.iter().enumerate().try_for_each(|(n, (side, clip, seconds))| {
        stage.from_side(side.to_radians());
        stage.jump();
        if let Some(c) = clip {
            stage.clip = Some(c.to_string());
        }
        let mut left = *seconds;
        while left > 0.0 {
            stage.step(STEP * 1.001, doc);
            // Cloth is worked out on other threads, one step behind.
            left -= STEP;
        }
        let mut shown = vec![];
        let s = &stage.scene;
        r.set_items(&doc.items(&s.objects, &Default::default(), &stage.figures(doc), &mut shown), &shown, false);
        r.set_lights(&doc.lights(&s.objects, &Default::default()));
        for _ in 0..r.frames_to_settle().max(2) {
            r.render(&stage.view(), *seconds, s.environment.exposure)?;
        }
        let i = r.screenshot(false)?;
        for (row, line) in i.rgba.chunks_exact(i.width as usize * 4).take(h).enumerate() {
            let to = (row * w * across + (n + 1) * w) * 4;
            let n = line.len().min(w * 4);
            sheet.rgba[to..to + n].copy_from_slice(&line[..n]);
        }
        Ok(())
    });
    r.set_pane(None);
    drawn?;
    Ok(sheet)
}

/// Where each piece lies on the table, side by side in rows, in metres, and how large the table is.
pub fn table(cuts: &[Cut]) -> (Vec<Vec2>, Vec2) {
    let mut order: Vec<(usize, Vec2, Vec2)> = cuts.iter().enumerate().filter(|(_, c)| !c.right).map(|(i, c)| {
        let (l, h) = c.line.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        (i, l, h)
    }).collect();
    order.sort_by(|a, b| (b.2.y - b.1.y).total_cmp(&(a.2.y - a.1.y)));
    let wide = order.iter().map(|o| o.2.x - o.1.x).fold(0.0, f32::max).max(1.0);
    const GAP: f32 = 0.05;
    let (mut at, mut row, mut all) = (vec2(GAP, GAP), 0.0f32, vec![Vec2::ZERO; cuts.len()]);
    let mut most = 0.0f32;
    for (i, l, h) in order {
        let size = h - l;
        if at.x > GAP && at.x + size.x > wide + GAP {
            at = vec2(GAP, at.y + row + GAP);
            row = 0.0;
        }
        // y goes down on the table.
        all[i] = vec2(at.x - l.x, at.y + h.y);
        at.x += size.x + GAP;
        row = row.max(size.y);
        most = most.max(at.x);
    }
    (all, vec2(most, at.y + row + GAP))
}
fn flat(g: &Garment, sheet: &mut Image, w: usize, h: usize) {
    let Ok(cuts) = cut::pieces(g) else { return };
    let (places, size) = table(&cuts);
    let k = (w as f32 / size.x).min(h as f32 / size.y);
    let wide = sheet.width as usize;
    for y in 0..h {
        for x in 0..w {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / k;
            let mut c = [236.0f32, 234.0, 230.0];
            for (i, cut) in cuts.iter().enumerate().filter(|(_, c)| !c.right) {
                let q = vec2(p.x - places[i].x, places[i].y - p.y);
                let (mut inside, mut far) = (false, f32::MAX);
                let n = cut.line.len();
                for i in 0..n {
                    let (a, b) = (cut.line[i], cut.line[(i + 1) % n]);
                    if (a.y <= q.y) != (b.y <= q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) { inside = !inside; }
                    far = far.min(q.distance(a + (b - a) * ((q - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0)));
                }
                if inside {
                    c = g.stuff(cut.fabric.as_deref()).color.0.map(|v| v as f32);
                }
                let line = (1.6 - far * k).clamp(0.0, 1.0);
                for v in &mut c { *v += (40.0 - *v) * line; }
            }
            let to = (y * wide + x) * 4;
            sheet.rgba[to..to + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_garment_is_sewn_worn_and_changed() {
        let mut doc = crate::doc::tests::project("tailor");
        let root = doc.root.clone();
        doc.make_character("blue", &Value::Null, None).unwrap();
        // Everything that the guide should name is in it.
        let g = guide();
        assert!(!g.contains('@') && g.contains("chiffon") && g.contains("tartan"));
        let v = sew(&mut doc, &json!({ "name": "red-skirt", "start_from": "circle-skirt", "change": { "fine": 0.05, "fabrics": { "satin": { "kind": "wool", "color": "#aa2020" } } }, "wear_on": ["blue"] })).unwrap();
        assert!(v["worn_by"][0] == "blue" && v["points"].as_u64().unwrap() > 100, "{v}");
        assert_eq!(open(&root, "red-skirt").unwrap().fabrics["satin"].kind, Kind::Wool);
        // A mistake leaves the older one and its wearer alone.
        let before = text(&root, "red-skirt").unwrap();
        assert!(sew(&mut doc, &json!({ "name": "red-skirt", "change": { "pieces": { "front": { "fabric": "gold" } } } })).unwrap_err().contains("gold"));
        assert!(sew(&mut doc, &json!({ "name": "../out", "start_from": "circle-skirt" })).is_err());
        assert_eq!(text(&root, "red-skirt").unwrap(), before);
        // Other colours for one wearer, and a wrong fabric says which there are.
        doc.make_character("blue", &json!({ "outfit": { "sewn": [{ "name": "red-skirt", "colors": { "satin": "#102030" } }] } }), None).unwrap();
        let e = doc.make_character("blue", &json!({ "outfit": { "sewn": [{ "name": "red-skirt", "colors": { "silk": "#102030" } }] } }), None).unwrap_err();
        assert!(e.contains("band") && e.contains("satin"), "{e}");
        assert!(doc.make_character("blue", &json!({ "outfit": { "sewn": ["red-skirt", "red-skirt"] } }), None).unwrap_err().contains("twice"));
        let v = list(&doc, &json!({ "pattern_of": "red-skirt" })).unwrap();
        assert!(v["pattern"]["pieces"]["front"].is_object() && v["garments"].as_array().unwrap().iter().any(|g| g["name"] == "red-skirt" && g["worn_by"][0] == "blue"));
        std::fs::remove_dir_all(&root).ok();
    }
}

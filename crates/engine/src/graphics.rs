//! Every graphics option of the engine in one list, by the names that other engines and games use for them. The page
//! for graphics and the AI tools both work from it. The values stay where they belong: most are part of a scene's look,
//! some belong to the project and the computer (`detail.rs`), and a few to the graphics card.

use crate::detail::Detail;
use crate::look::{Environment, Knob};
use serde_json::{Map, Value, json};

/// What an option asks of the graphics card once it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cost {
    Nothing,
    Little,
    Some,
    Much,
}
impl Cost {
    pub fn words(self) -> &'static str {
        match self {
            Self::Nothing => "Costs nothing worth measuring",
            Self::Little => "Costs a little speed",
            Self::Some => "Costs some speed",
            Self::Much => "Costs a lot of speed",
        }
    }
}

/// Where the value is kept.
#[derive(Clone, Copy, Debug)]
pub enum At {
    /// In the look of the scene, by the same name.
    Look,
    /// In the project's `graphics.json`. Each step has a name and its value, where null is up to the quality level.
    Project(&'static [(&'static str, &'static str)]),
    /// With the graphics card, until the engine closes.
    Card,
}

pub struct Item {
    pub id: &'static str,
    /// As people look for it.
    pub name: &'static str,
    pub cost: Cost,
    pub at: At,
    /// Empty for those of a look, which explain themselves.
    about: &'static str,
}

pub struct Group {
    pub name: &'static str,
    pub items: &'static [Item],
}

const fn look(id: &'static str, name: &'static str, cost: Cost) -> Item {
    Item { id, name, cost, at: At::Look, about: "" }
}
const fn project(id: &'static str, name: &'static str, cost: Cost, steps: &'static [(&'static str, &'static str)], about: &'static str) -> Item {
    Item { id, name, cost, at: At::Project(steps), about }
}
const fn card(id: &'static str, name: &'static str, cost: Cost, about: &'static str) -> Item {
    Item { id, name, cost, at: At::Card, about }
}

const AUTO: (&str, &str) = ("Auto", "null");

use Cost::{Little, Much, Nothing, Some as Medium};
pub const GROUPS: &[Group] = &[
    Group { name: "speed and smoothness", items: &[
        card("quality", "Quality level", Medium, "Sets all the fine points that stand on Auto at once: low, medium, high or ultra"),
        card("upscale", "Upscaling (TAAU)", Nothing, "Draws the scene smaller and builds the full picture from several frames, which is faster. Native keeps the full size and only smooths (TAA)"),
        card("dlss", "DLSS super resolution", Little, "NVIDIA's network does the upscaling. Needs an RTX card and a build with it"),
        card("ray_tracing", "Ray tracing", Much, "Exact shadows and reflections from traced light. Needs a card that can do it"),
        card("reflex", "NVIDIA Reflex", Nothing, "Less delay between the mouse and the picture. Needs an NVIDIA card"),
        project("edges", "Anti-aliasing (MSAA, FXAA)", Medium, &[("Off", "\"off\""), ("FXAA", "\"fxaa\""), ("MSAA 4x", "\"msaa\"")], "Smooths the stairs on slanted edges. MSAA is the sharpest. FXAA is faster and a little softer. With upscaling the frames smooth each other and this rests"),
        project("vsync", "V-Sync", Nothing, &[AUTO, ("Off", "false"), ("On", "true")], "Waits for the screen, so the picture never tears. Off gives the most frames"),
        project("fps_limit", "Frame rate limit", Nothing, &[("None", "0"), ("30", "30"), ("60", "60"), ("120", "120"), ("144", "144"), ("240", "240")], "No more frames than this each second while playing, for a cooler and quieter computer. Speed measurements run free"),
    ] },
    Group { name: "materials", items: &[
        look("real_materials", "PBR materials (metal, roughness)", Little),
        look("texture_detail", "Texture detail", Nothing),
        look("relief", "Parallax occlusion mapping", Medium),
        look("normal_strength", "Normal maps", Nothing),
        look("micro_detail", "Detail normal maps", Little),
        look("imperfections", "Surface imperfections", Little),
        look("edge_wear", "Edge wear", Little),
        look("decals", "Decals (grime, markings)", Little),
        look("decal_signs", "Painted decals", Nothing),
        look("rough_shine", "Multiple scattering on metal", Nothing),
        look("weathering", "Weathering and dirt", Nothing),
        look("wetness", "Wet surfaces and puddles", Little),
        look("facets", "Flat shading", Nothing),
        project("texture_size", "Texture quality", Nothing, &[AUTO, ("512", "512"), ("1K", "1024"), ("2K", "2048"), ("4K", "4096")], "The largest width of pictures on surfaces, in pixels. Needs memory on the graphics card, hardly any speed"),
        project("texture_filtering", "Anisotropic filtering", Little, &[("1x", "1"), ("2x", "2"), ("4x", "4"), ("8x", "null"), ("16x", "16")], "Keeps floors and roads sharp far away. 8x is usual"),
    ] },
    Group { name: "geometry", items: &[
        look("micro_bevels", "Micro-bevels", Little),
        look("panel_seams", "Panel seams", Little),
        look("panel_size", "Panel size", Nothing),
        look("silhouette", "Silhouette detail", Medium),
        look("clutter", "Procedural clutter", Medium),
    ] },
    Group { name: "light", items: &[
        look("hdri", "HDRI lighting", Nothing),
        look("hdri_strength", "HDRI brightness", Nothing),
        look("hdri_turn", "HDRI turn", Nothing),
        look("bounce", "Bounce light (GI)", Little),
        look("near_bounce", "Screen space global illumination (SSGI)", Much),
        look("occlusion", "Ambient occlusion (SSAO, GTAO)", Little),
        project("occlusion_quality", "Ambient occlusion quality", Medium, &[AUTO, ("Off", "0"), ("Low", "1"), ("Medium", "2"), ("High", "3")], "How closely dark corners are looked at"),
        look("micro_shadows", "Micro shadows", Nothing),
        project("light_probes", "Light probes", Little, &[AUTO, ("500", "500"), ("1000", "1000"), ("2000", "2000"), ("4000", "4000")], "In how many places the bounced light is measured, at most. More follow small rooms better"),
        look("ambient_strength", "Ambient light", Nothing),
        look("rim_light", "Rim lighting", Nothing),
        look("subsurface", "Subsurface scattering (SSS)", Little),
    ] },
    Group { name: "shadows", items: &[
        project("soft_shadows", "Soft shadows (PCSS)", Medium, &[AUTO, ("Off", "false"), ("On", "true")], "Shadows are sharp where things touch and blur with distance"),
        look("sun_softness", "Size of the sun (penumbra)", Nothing),
        project("shadow_size", "Shadow resolution", Medium, &[AUTO, ("1K", "1024"), ("2K", "2048"), ("4K", "4096"), ("8K", "8192")], "Width of each shadow map. More gives sharper edges"),
        project("shadow_samples", "Shadow filtering (PCF)", Medium, &[AUTO, ("4", "4"), ("8", "8"), ("16", "16"), ("32", "32")], "How often each point looks at the shadow map. More is smoother"),
        project("shadow_distance", "Shadow distance (cascades)", Little, &[("Near", "0.5"), ("Usual", "null"), ("Far", "2"), ("Very far", "4")], "How far the sharp maps of the sun reach. Far ones get coarser"),
        look("contact_shadows", "Contact shadows (screen space)", Little),
        look("cloud_shadows", "Cloud shadows", Little),
    ] },
    Group { name: "reflections", items: &[
        look("reflections", "Reflections", Nothing),
        project("reflection_steps", "Screen space reflections (SSR)", Medium, &[AUTO, ("Off", "0"), ("16", "16"), ("32", "32"), ("64", "64")], "How many steps a reflected ray takes through the picture. More finds more"),
        project("reflection_size", "Reflection probe quality", Little, &[AUTO, ("64", "64"), ("128", "128"), ("256", "256"), ("512", "512")], "Width of the picture of the surroundings that smooth things mirror"),
    ] },
    Group { name: "air and weather", items: &[
        look("mist_density", "Volumetric fog", Nothing),
        look("shafts", "Volumetric light (god rays)", Nothing),
        look("mist_patches", "Uneven fog", Little),
        project("fog_steps", "Volumetric quality", Medium, &[AUTO, ("Off", "0"), ("8", "8"), ("16", "16"), ("32", "32")], "How many steps light takes through the mist. More gives finer shafts"),
        look("haze", "Depth fog (distance haze)", Nothing),
        look("clouds", "Clouds", Little),
        look("dust", "Dust in the light", Nothing),
        look("rain", "Rain", Little),
        look("snow", "Snow", Little),
    ] },
    Group { name: "land and distance", items: &[
        project("distance_detail", "Level of detail (LOD)", Medium, &[("Low", "0.5"), ("Usual", "null"), ("High", "2"), ("Highest", "4")], "How early far things are drawn with fewer triangles"),
        look("grass", "Grass", Medium),
        project("grass_amount", "Foliage density", Medium, &[("Few", "0.4"), ("Usual", "null"), ("More", "1.5"), ("Most", "2")], "How many blades stand in each patch of grass, on every scene"),
        look("flowers", "Wild flowers", Nothing),
    ] },
    Group { name: "camera and lens", items: &[
        look("bloom", "Bloom", Little),
        look("halo", "Diffusion glow", Little),
        look("motion_blur", "Motion blur", Little),
        look("blur", "Depth of field (bokeh)", Little),
        look("focus", "Focus distance", Nothing),
        look("lens_flare", "Lens flare", Little),
        look("lens_streaks", "Anamorphic streaks", Little),
        look("lens_dirt", "Lens dirt", Little),
        look("lens_distortion", "Lens distortion", Nothing),
        look("lens_fringe", "Chromatic aberration", Nothing),
        look("vignette", "Vignette", Nothing),
        look("grain", "Film grain", Nothing),
        look("cinema_bars", "Cinema bars (letterbox)", Nothing),
    ] },
    Group { name: "colour", items: &[
        look("tone", "Tone mapping (ACES, AgX)", Nothing),
        look("exposure", "Exposure", Nothing),
        look("adapt", "Auto exposure (eye adaptation)", Nothing),
        look("local_exposure", "Local exposure", Little),
        look("contrast", "Contrast", Nothing),
        look("saturation", "Saturation", Nothing),
        look("vibrance", "Vibrance", Nothing),
        look("gamma", "Gamma (middle tones)", Nothing),
        look("black_level", "Black level (lift)", Nothing),
        look("warmth", "White balance", Nothing),
        look("green_tint", "White balance tint", Nothing),
        look("shadow_tint", "Split toning: shadows", Nothing),
        look("highlight_tint", "Split toning: highlights", Nothing),
        look("sharpness", "Sharpening (CAS)", Nothing),
    ] },
    Group { name: "drawn styles", items: &[
        look("light_bands", "Cel shading", Nothing),
        look("outline", "Outlines", Little),
        look("paint", "Brush strokes (Kuwahara)", Medium),
        look("pixel_size", "Pixel art", Nothing),
        look("color_levels", "Colour steps with dithering", Nothing),
        look("pattern", "Drawn patterns", Nothing),
    ] },
];

/// Many options at once.
pub struct Recipe {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// What differs from the plain start that they share, as JSON.
    values: &'static str,
}

/// Everything that a recipe touches, at rest. So going from one to the next leaves nothing behind.
const REST: &str = r#"{"quality": "high", "edges": "msaa", "contact_shadows": 0, "micro_shadows": 0, "near_bounce": 0, "relief": 0, "micro_detail": 0, "rough_shine": false,
    "local_exposure": 0, "motion_blur": 0, "imperfections": 0, "edge_wear": 0, "micro_bevels": 0, "subsurface": 0, "lens_flare": 0, "lens_streaks": 0, "lens_dirt": 0, "cinema_bars": 0,
    "shadow_size": null, "texture_filtering": null, "distance_detail": null, "grass_amount": null, "occlusion_quality": null}"#;

pub const RECIPES: [Recipe; 4] = [
    Recipe { id: "fast", name: "Fast", about: "The most frames, for older computers and quick games", values: r#"{"quality": "low", "edges": "fxaa", "grass_amount": 0.6}"# },
    Recipe { id: "balanced", name: "Balanced", about: "How Railshot starts: clean and very fast", values: "{}" },
    Recipe {
        id: "high_end",
        name: "High end",
        about: "The most real surfaces and light, for strong graphics cards",
        values: r#"{"quality": "ultra", "contact_shadows": 0.8, "micro_shadows": 0.6, "near_bounce": 1, "relief": 0.5, "micro_detail": 0.6, "rough_shine": true, "imperfections": 0.35, "edge_wear": 0.3, "micro_bevels": 0.5, "subsurface": 0.3, "local_exposure": 0.25, "texture_filtering": 16, "distance_detail": 2}"#,
    },
    Recipe {
        id: "film",
        name: "Film",
        about: "Like a film camera: soft movement, flares and bars",
        values: r#"{"contact_shadows": 0.8, "micro_shadows": 0.6, "motion_blur": 0.5, "lens_flare": 0.35, "lens_streaks": 0.3, "lens_dirt": 0.4, "cinema_bars": 0.1}"#,
    },
];

impl Recipe {
    pub fn find(id: &str) -> Result<&'static Self, String> {
        RECIPES.iter().find(|r| r.id == id).ok_or_else(|| format!("there is no preset '{id}'. There are: {}", RECIPES.iter().map(|r| r.id).collect::<Vec<_>>().join(", ")))
    }
    pub fn values(&self) -> Map<String, Value> {
        let read = |t: &str| serde_json::from_str::<Map<String, Value>>(t).unwrap_or_default();
        let mut all = read(REST);
        all.extend(read(self.values));
        all
    }
}

pub fn find(id: &str) -> Option<&'static Item> {
    GROUPS.iter().flat_map(|g| g.items).find(|i| i.id == id)
}

impl Item {
    /// `of` is any look.
    pub fn about(&self, of: &mut Environment) -> &'static str {
        if self.about.is_empty() { of.all().into_iter().find(|s| s.name == self.id).map_or("", |s| s.about) } else { self.about }
    }
    pub fn fits(&self, words: &str, about: &str) -> bool {
        let text = format!("{} {} {about}", self.name, self.id.replace('_', " ")).to_lowercase();
        words.split_whitespace().all(|w| text.contains(&w.to_lowercase()))
    }
}

/// Changes, each sent to where it belongs.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub look: Map<String, Value>,
    pub card: Map<String, Value>,
    /// None when nothing of the project changes.
    pub detail: Option<Detail>,
}

/// Sort what somebody wants. Null is how the engine starts.
pub fn sort(values: &Map<String, Value>, now: &Detail) -> Result<Changes, String> {
    let (mut out, usual) = (Changes::default(), json!(Environment::default()));
    let mut detail = json!(now);
    let before = detail.clone();
    for (id, v) in values {
        let item = find(id).ok_or_else(|| format!("there is no graphics option '{id}'. list_graphics_options has them all"))?;
        match item.at {
            At::Look => drop(out.look.insert(id.clone(), if v.is_null() { usual[id].clone() } else { v.clone() })),
            At::Card if v.is_null() => return Err(format!("{id} needs a value")),
            At::Card => drop(out.card.insert(id.clone(), v.clone())),
            At::Project(_) if v.is_null() => drop(detail.as_object_mut().and_then(|d| d.remove(id))),
            At::Project(_) => detail[id] = v.clone(),
        }
    }
    if detail != before {
        let d: Detail = serde_json::from_value(detail).map_err(|e| e.to_string())?;
        d.check()?;
        out.detail = Some(d);
    }
    Ok(out)
}

/// Numbers as people wrote them, without what is lost on the way to 32 bits and back.
pub fn tidy(v: &Value) -> Value {
    v.as_f64().filter(|_| v.is_f64()).map_or_else(|| v.clone(), |n| json!((n * 1e4).round() / 1e4))
}

/// The whole list for AI tools, or the part about some words. `card` has what the graphics card does now.
pub fn explain(env: &Environment, detail: &Detail, card: &Value, words: &str) -> Value {
    let (looks, start) = (json!(env), json!(Environment::default()));
    let (project, mut env) = (json!(detail), env.clone());
    let mut groups = Map::new();
    for g in GROUPS {
        let mut all = vec![];
        for i in g.items {
            let about = i.about(&mut env);
            if !i.fits(words, about) && !g.name.contains(words) {
                continue;
            }
            let (now, values) = match i.at {
                At::Look => {
                    let values = match env.all().into_iter().find(|s| s.name == i.id).map(|s| s.knob) {
                        Some(Knob::Number(_, (a, b))) => json!(format!("{a} to {b}")),
                        Some(Knob::Colour(_)) => json!("#rrggbb"),
                        Some(Knob::Sky(_)) => json!("studio, the name of a panorama in the project's skies folder, or the path of one (.hdr, .png, .jpg) to bring it in. Empty is none"),
                        Some(Knob::Curve(_)) => json!("film, natural, neutral or none"),
                        _ => json!("true or false"),
                    };
                    (tidy(&looks[i.id]), values)
                }
                At::Project(steps) => (project[i.id].clone(), json!(steps.iter().map(|s| s.1).collect::<Vec<_>>().join(", "))),
                At::Card => (card[i.id].clone(), Value::Null),
            };
            let mut v = json!({ "option": i.id, "name": i.name, "now": now, "does": about, "cost": format!("{:?}", i.cost).to_lowercase() });
            if !values.is_null() {
                v["values"] = values;
            }
            if matches!(i.at, At::Look) && looks[i.id] != start[i.id] {
                v["usual"] = tidy(&start[i.id]);
            }
            v["kept_in"] = json!(match i.at {
                At::Look => "the scene's look",
                At::Project(_) => "the project, for all scenes",
                At::Card => "this computer, until the engine closes",
            });
            all.push(v);
        }
        if !all.is_empty() {
            groups.insert(g.name.into(), json!(all));
        }
    }
    Value::Object(groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_leads_somewhere() {
        let mut env = Environment::default();
        let names: Vec<&str> = env.all().iter().map(|s| s.name).collect();
        let mut seen = std::collections::BTreeSet::new();
        for i in GROUPS.iter().flat_map(|g| g.items) {
            assert!(seen.insert(i.id), "{} is there twice", i.id);
            assert!(!i.about(&mut env).is_empty(), "{} has no words", i.id);
            match i.at {
                At::Look => assert!(names.contains(&i.id), "no look has {}", i.id),
                At::Card => assert!(["quality", "upscale", "dlss", "ray_tracing", "reflex"].contains(&i.id)),
                At::Project(steps) => {
                    for (name, v) in steps {
                        let v: Value = serde_json::from_str(v).unwrap();
                        let values = Map::from_iter([(i.id.to_string(), v)]);
                        assert!(sort(&values, &Detail::default()).is_ok(), "{}: {name} can't be chosen", i.id);
                    }
                }
            }
        }
        assert!(seen.len() > 60);
    }

    #[test]
    fn presets_hold_and_leave_nothing_behind() {
        for r in &RECIPES {
            let c = sort(&r.values(), &Detail::default()).unwrap();
            let mut e = json!(Environment::default());
            e.as_object_mut().unwrap().extend(c.look.clone());
            assert!(serde_json::from_value::<Environment>(e.clone()).is_ok(), "{}", r.id);
            if r.id == "balanced" {
                // Whole numbers and fractions are not the same to JSON.
                let same: Environment = serde_json::from_value(e).unwrap();
                assert_eq!((same, c.detail), (Environment::default(), None));
            }
        }
        let high = sort(&Recipe::find("high_end").unwrap().values(), &Detail::default()).unwrap().detail.unwrap();
        assert_eq!(high.texture_filtering, Some(16));
        assert_eq!(sort(&Recipe::find("balanced").unwrap().values(), &high).unwrap().detail, Some(Detail::default()));
    }

    #[test]
    fn options_are_found_by_what_people_call_them() {
        let card = json!({ "quality": "high" });
        for (words, id) in [("ssao", "occlusion"), ("pbr", "real_materials"), ("motion blur", "motion_blur"), ("god rays", "shafts"), ("anisotropic", "texture_filtering"), ("lod", "distance_detail")] {
            let found = explain(&Environment::default(), &Detail::default(), &card, words).to_string();
            assert!(found.contains(&format!("\"option\":\"{id}\"")), "{words}");
        }
        // The words of artists, as they write them to an AI.
        for (words, id) in [
            ("PBR materials", "real_materials"), ("Surface imperfections", "imperfections"), ("Normal maps", "normal_strength"), ("Weathering", "weathering"), ("Edge wear", "edge_wear"), ("Decals", "decals"),
            ("HDRI lighting", "hdri"), ("Contact shadows", "contact_shadows"), ("Ambient occlusion", "occlusion"), ("Bounce light", "bounce"), ("Rim lighting", "rim_light"), ("Subsurface scattering", "subsurface"), ("Volumetric light", "shafts"),
            ("Micro-bevels", "micro_bevels"), ("Panel seams", "panel_seams"), ("Silhouette detail", "silhouette"), ("Procedural clutter", "clutter"),
            ("ACES tone mapping", "tone"), ("Depth fog", "haze"), ("Subtle bloom", "bloom"), ("Depth of field", "blur"), ("global illumination", "bounce"), ("aerial perspective", "haze"),
        ] {
            let found = explain(&Environment::default(), &Detail::default(), &card, words).to_string();
            assert!(found.contains(&format!("\"option\":\"{id}\"")), "{words}");
        }
        assert!(sort(&Map::from_iter([("shiny".into(), json!(1))]), &Detail::default()).unwrap_err().contains("no graphics option"));
    }
}

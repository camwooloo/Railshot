//! Graphics styles: everything that decides how a scene looks, apart from its objects.
//!
//! A style is a full set of the settings below. The table is the only list of them: the scene
//! format, the checks and the descriptions that AI tools read all come from it.

use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    None,
    Film,
    Natural,
    Neutral,
}

impl Tone {
    pub const ALL: [Tone; 4] = [Tone::Film, Tone::Natural, Tone::Neutral, Tone::None];
    pub fn label(self) -> &'static str {
        match self {
            Tone::None => "None",
            Tone::Film => "Film",
            Tone::Natural => "Natural",
            Tone::Neutral => "Neutral",
        }
    }
}

/// A setting that the editor can show and AI tools can read about.
trait Setting {
    fn check(&self, name: &str, range: (f32, f32)) -> Result<(), String>;
    fn describe(range: (f32, f32)) -> String;
}
impl Setting for f32 {
    fn check(&self, name: &str, (low, high): (f32, f32)) -> Result<(), String> {
        (low..=high).contains(self).then_some(()).ok_or_else(|| format!("{name} must be from {low} to {high}"))
    }
    fn describe((low, high): (f32, f32)) -> String {
        format!("{low} to {high}")
    }
}
impl Setting for Rgb {
    fn check(&self, _: &str, _: (f32, f32)) -> Result<(), String> {
        Ok(())
    }
    fn describe(_: (f32, f32)) -> String {
        "#rrggbb".into()
    }
}
impl Setting for bool {
    fn check(&self, _: &str, _: (f32, f32)) -> Result<(), String> {
        Ok(())
    }
    fn describe(_: (f32, f32)) -> String {
        "true or false".into()
    }
}
/// A name, such as that of a picture.
impl Setting for String {
    fn check(&self, name: &str, _: (f32, f32)) -> Result<(), String> {
        (self.len() < 200 && !self.contains(['/', '\\'])).then_some(()).ok_or_else(|| format!("{name} must be a name without a path"))
    }
    fn describe(_: (f32, f32)) -> String {
        "studio, or the name of an .hdr panorama in the project's skies folder. Empty is none".into()
    }
}
impl Setting for Tone {
    fn check(&self, _: &str, _: (f32, f32)) -> Result<(), String> {
        Ok(())
    }
    fn describe(_: (f32, f32)) -> String {
        "film, natural, neutral or none".into()
    }
}

/// Where a number setting is, for the editor's sliders.
pub enum Knob<'a> {
    Number(&'a mut f32, (f32, f32)),
    Colour(&'a mut Rgb),
    Switch(&'a mut bool),
    Curve(&'a mut Tone),
    Sky(&'a mut String),
}
trait AsKnob {
    fn knob(&mut self, range: (f32, f32)) -> Knob<'_>;
}
impl AsKnob for f32 {
    fn knob(&mut self, range: (f32, f32)) -> Knob<'_> {
        Knob::Number(self, range)
    }
}
impl AsKnob for Rgb {
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Colour(self)
    }
}
impl AsKnob for bool {
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Switch(self)
    }
}
impl AsKnob for String {
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Sky(self)
    }
}
impl AsKnob for Tone {
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Curve(self)
    }
}

pub struct Shown<'a> {
    pub group: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub knob: Knob<'a>,
}

const ANY: (f32, f32) = (0.0, 0.0);

macro_rules! settings {
    ($($group:literal { $($name:ident: $type:ty = $default:expr, $range:expr, $about:literal;)* })*) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Environment { $($(pub $name: $type,)*)* }

        impl Default for Environment {
            fn default() -> Self {
                Self { $($($name: $default,)*)* }
            }
        }

        impl Environment {
            pub fn check(&self) -> Result<(), String> {
                $($(Setting::check(&self.$name, stringify!($name), $range)?;)*)*
                Ok(())
            }
            pub fn all(&mut self) -> Vec<Shown<'_>> {
                vec![$($(Shown { group: $group, name: stringify!($name), about: $about, knob: self.$name.knob($range) },)*)*]
            }
            /// What every setting does to the picture, with the value it has now.
            pub fn explain(&self) -> Value {
                let mut groups = serde_json::Map::new();
                $({
                    let mut g = serde_json::Map::new();
                    $(g.insert(stringify!($name).into(), json!({
                        "now": self.$name, "values": <$type as Setting>::describe($range), "does": $about,
                    }));)*
                    groups.insert($group.into(), Value::Object(g));
                })*
                Value::Object(groups)
            }
        }
    };
}

settings! {
    "sky and sun" {
        sky_strength: f32 = 0.0, (0.0, 10.0), "Brightness of the sky, which also lights everything outdoors. 0 means no sky, for closed rooms and black backgrounds. 1 is a normal day, 0.05 a night";
        sky_top: Rgb = Rgb::hex(0x2f62ad), ANY, "Colour of the sky overhead. It tints all shadows outdoors";
        sky_horizon: Rgb = Rgb::hex(0xa9c4de), ANY, "Colour of the sky near the horizon, and of far things when there is haze";
        sky_ground: Rgb = Rgb::hex(0x4b463f), ANY, "Colour below the horizon, which lights undersides";
        clouds: f32 = 0.0, (0.0, 1.0), "How much of the sky clouds cover";
        cloud_strokes: f32 = 0.0, (0.0, 1.0), "Draws the clouds out into soft, thin strokes, as with a wide brush. 0 keeps round heaps";
        cloud_towers: f32 = 0.0, (0.0, 1.0), "Tall heaped clouds that stand above the horizon, painted as in a summer anime film. More makes them higher and closer together";
        fire: f32 = 0.0, (0.0, 3.0), "A great fire that glows behind the horizon and lights the smoke above it red. 1 is a burning city, 2 the end of the world";
        fire_turn: f32 = 0.0, (-360.0, 360.0), "Where that fire is, in degrees like a yaw: 0 is towards -Z, 90 towards -X";
        stars: f32 = 0.0, (0.0, 3.0), "Brightness of stars, for night and space";
        hdri: String = String::new(), ANY, "A picture of a whole sky (an .hdr panorama) that lights the scene and shows in everything that shines, as in films and car adverts. studio comes with the engine, others lie in the project's skies folder. It takes the place of the painted sky. Give the scene a sun as well where hard shadows are wanted";
        hdri_strength: f32 = 1.0, (0.0, 10.0), "Brightness of that picture and of its light";
        hdri_turn: f32 = 0.0, (-360.0, 360.0), "Turns that picture around the scene, in degrees, so that its bright side stands where you want it";
        sun_strength: f32 = 0.0, (0.0, 50.0), "Strength of the sun or moon. 0 is none, 4 is bright daylight next to a sky of 1, 0.15 is moonlight";
        sun_color: Rgb = Rgb::hex(0xfff1dc), ANY, "Nearly white at noon, orange at sunset, pale blue for the moon";
        sun_turn: f32 = 35.0, (-360.0, 360.0), "Where the sun stands, in degrees like a yaw: 0 is towards -Z, 90 towards -X";
        sun_height: f32 = 45.0, (-10.0, 90.0), "Height of the sun in degrees. Low gives long shadows, 90 is straight above";
        sun_softness: f32 = 0.25, (0.0, 5.0), "How quickly shadows blur away from what casts them. 0 is hard as in space, 0.25 is real, 3 is dreamy. Needs quality high or ultra";
    }
    "light and shadow" {
        ambient: Rgb = Rgb::hex(0x9fb6d8), ANY, "Colour of the even light from everywhere";
        ambient_strength: f32 = 0.02, (0.0, 5.0), "Even light from everywhere, so that nothing is pure black. High values look flat";
        bounce: f32 = 1.0, (0.0, 4.0), "Light that bounces from surface to surface and carries their colour (global illumination). 1 is real, more is softer and brighter";
        occlusion: f32 = 1.0, (0.0, 3.0), "Darkening in corners and where things touch. 1 is real, 2 is gritty, 0 is flat";
        reflections: f32 = 1.0, (0.0, 2.0), "How much surfaces shine and reflect. 0 makes everything matt, as in a drawing";
        shafts: f32 = 1.0, (0.0, 5.0), "How strongly lamps and sun light up the mist, with shafts of light. Needs some mist, and quality high or ultra";
        contact_shadows: f32 = 0.0, (0.0, 1.0), "Small sharp shadows where things touch the ground, looked up in the picture (screen space shadows). For pebbles, feet and folds that shadow maps miss. 0.8 is good. 0 costs nothing";
        micro_shadows: f32 = 0.0, (0.0, 1.0), "The gaps inside a material shade themselves when light falls in from the side, so stone and bark get depth. Costs next to nothing";
        near_bounce: f32 = 0.0, (0.0, 3.0), "Light that bounces between things close together, looked up in the picture (screen space global illumination). Bright and glowing things colour what stands beside them. 1 is real. One of the costlier options";
        cloud_shadows: f32 = 0.0, (0.0, 1.0), "Shadows of clouds that drift over the land. Needs a sun";
    }
    "air and weather" {
        mist: Rgb = Rgb::hex(0x302c2c), ANY, "Colour of the mist where no lamp lights it";
        mist_density: f32 = 0.028, (0.0, 0.5), "Mist, thicker near the floor. 0.03 is a dusty hall, 0.1 thick fog. Drawn models fade into it from 5 metres on";
        mist_patches: f32 = 0.0, (0.0, 1.0), "Mist in drifting patches instead of an even veil. Needs mist and shafts, and quality high or ultra";
        haze: f32 = 0.0, (0.0, 5.0), "Far things fade into the horizon's colour (aerial perspective). 1 is a clear day, 5 hides what is 200 metres away. Needs a sky";
        dust: f32 = 1.0, (0.0, 2.0), "Specks that drift through the light";
        wetness: f32 = 0.0, (0.0, 1.0), "Dark, shiny surfaces with puddles that mirror lights";
        grass: f32 = 0.0, (0.0, 1.0), "Real blades of grass on everything made of the material grass, with wind, and bent by whoever walks through. 0 is none, 0.6 a meadow, 1 very thick. Paths and floors that lie on the ground stay free";
        grass_height: f32 = 0.4, (0.05, 2.0), "Height of that grass in metres. 0.1 is a lawn, 0.4 a meadow, 0.9 tall wild grass";
        grass_tip: Rgb = Rgb::hex(0xa9b84a), ANY, "Colour of the tips of the grass. The rest takes the colour of the ground. Gold gives dry, late summer grass";
        flowers: f32 = 0.0, (0.0, 1.0), "Wild flowers in that grass";
        grass_fine: f32 = 0.0, (0.0, 1.0), "Thinner blades, with single long ones that stand out above the others, as on dry land. 0 is a full green meadow";
        grass_patches: f32 = 0.0, (0.0, 1.0), "Bare earth between the grass. 0 is an even meadow, 0.5 has open places all over, 0.9 leaves only a few tufts";
        rain: f32 = 0.0, (0.0, 1.0), "Falling rain, with rings in puddles. Set wetness as well";
        snow: f32 = 0.0, (0.0, 1.0), "Falling snow that also lies on top of things";
        petals: f32 = 0.0, (0.0, 1.0), "Cherry blossom petals that tumble through the air. Not together with rain or snow";
        embers: f32 = 0.0, (0.0, 1.0), "Glowing sparks and ash that drift through the air, as near a burning battlefield. Not together with rain, snow or petals";
    }
    "drawing" {
        light_bands: f32 = 0.0, (0.0, 8.0), "0 is realistic light. 2 or 3 gives light in clear steps, as in a cartoon";
        real_materials: bool = true, ANY, "Physically based materials (PBR): every surface has real roughness, metal and bumps, and reflects what is around it. On by default. Off gives plain, matt colours as in simple or drawn games, and is a little faster";
        texture_detail: f32 = 1.0, (0.0, 1.0), "How much of the fine pattern of materials shows. 0 gives clean, plain colours, as in cartoons and low-poly games";
        pattern: f32 = 0.0, (0.0, 1.0), "Used when texture_detail is low: draws the large shapes in materials cleanly, such as every stone, brick, plank and tile. 1 gives drawn styles their detail";
        weathering: f32 = 0.5, (0.0, 1.0), "Broad stains, streaks down walls, dirt near the ground and moss on top, so that large surfaces never look empty. 0 is brand new, 1 is old and worn";
        relief: f32 = 0.0, (0.0, 1.0), "Real depth in flat materials (parallax occlusion mapping): joints between bricks and stones sink in as you move past. 0.5 is real. Costs some speed";
        micro_detail: f32 = 0.0, (0.0, 1.0), "Fine grain on surfaces right in front of the camera (detail normal maps), so that nothing looks smeared up close";
        normal_strength: f32 = 1.0, (0.0, 2.0), "How deep the bumps of all materials look (normal maps). 1 is as they were made, 0 is smooth, 2 is rugged";
        imperfections: f32 = 0.0, (0.0, 1.0), "Dust that settles on top, smudges and fine scuffs and scratches, so that nothing looks fresh from a computer. Best seen up close and on shiny things. 0.5 is a used room";
        edge_wear: f32 = 0.0, (0.0, 1.0), "Corners and edges are rubbed bright and bare, on every thing and every model. 0.5 is well used, 1 is battered. Some materials have a little of it by themselves";
        decals: f32 = 0.0, (0.0, 1.0), "Stains, oil, cracks, runs down walls and painted signs, strewn over walls and floors by themselves. 0.3 is a lived-in place, 1 is full of them. They are not placed one by one";
        decal_signs: f32 = 0.2, (0.0, 1.0), "How many of those are painted markings: arrows, numbers, warning stripes. The rest is grime and cracks. Needs decals";
        subsurface: f32 = 0.0, (0.0, 1.0), "Light sinks into soft materials and glows through them: plastic, wax, ceramic, plaster, and pictures of anything but metal. Shadows on them get warm, soft edges. Single objects can have more by their finish";
        micro_bevels: f32 = 0.0, (0.0, 1.0), "Edges look slightly rounded and catch the light, as those of real things do. It works on every box and model, by shading: the outline stays as sharp as it was built";
        panel_seams: f32 = 0.0, (0.0, 1.0), "Fine gaps between plates, with small bolts, on metal, plastic, ceramic and plain colours. For machines, ships and science fiction. They are drawn into the surface, not built";
        panel_size: f32 = 0.8, (0.1, 4.0), "Width of those plates in metres. Small things get smaller ones by themselves";
        silhouette: f32 = 0.0, (0.0, 1.0), "Breaks up the straight outlines of walls, blocks and pillars with real pieces along their edges: broken stone on stone, small plates on metal. Only on boxes and cylinders that stand still. Models keep the outline they were built with. Nothing bumps into the pieces";
        clutter: f32 = 0.0, (0.0, 1.0), "Pebbles, chips and splinters strewn over floors and land, more of them along walls. They are real shapes with shadows, but nobody bumps into them. 0.3 is a used floor, 1 is rubble. On very wide floors most of them lie around where the game begins";
        rough_shine: bool = false, ANY, "Rough metal keeps the light that bounces inside its tiny grooves (multiple scattering), so it is brighter and richer in colour";
        facets: bool = false, ANY, "Every triangle is one flat face, for a low-poly look. Best on rocks, crystals and models";
        rim_light: f32 = 0.0, (0.0, 3.0), "A bright edge around things, to lift them from the background";
        drawing_light: f32 = 0.0, (0.0, 2.0), "For drawn models: how much sunlight, shadows and lamps shape them. 0 shows them exactly as painted, 1 mixes the drawing with real light";
        drawing_tint: Rgb = Rgb::hex(0xffffff), ANY, "For drawn models: the daylight that falls on them. White is as painted, orange is evening, dark blue is night. Lamps and what glows stand out against it";
        figure_light: f32 = 0.30, (0.0, 1.0), "For anime characters: how much they keep the same brightness in dark and bright places, so that faces stay clear. 0 leaves them to the light of the scene";
        outline: f32 = 0.0, (0.0, 10.0), "Width of the drawn lines around things, in pixels at 1080p. 2 is a comic, 5 is bold";
        outline_color: Rgb = Rgb::hex(0x0c0a10), ANY, "Colour of the lines. A dark tone of the scene's main colour is softer than black";
        color_edge: f32 = 0.0, (0.0, 20.0), "Width of a line of pure colour beside whatever stands in front of something farther away, as in a print whose colours slipped, in pixels at 1080p. 3 is a hint, 7 is bold. It fades out beyond 10 metres. Suits characters that are drawn in ink";
        color_edge_uneven: f32 = 0.7, (0.0, 1.0), "How much the width of that line changes along its way, as if a pen had drawn it. 0 is even, 1 breaks it here and there";
        color_edge_left: Rgb = Rgb::hex(0x22b8e6), ANY, "Colour of that line on the left side of things";
        color_edge_right: Rgb = Rgb::hex(0xf0323c), ANY, "Colour of that line on the right side of things";
        paint: f32 = 0.0, (0.0, 1.0), "Turns the picture into brush strokes. 0.4 is soft gouache, 1 is broad oil paint";
        pixel_size: f32 = 1.0, (1.0, 40.0), "Size of the pixels, for a retro look. 1 is off, 4 to 8 is pixel art";
        color_levels: f32 = 0.0, (0.0, 32.0), "Limits the number of steps for red, green and blue, with a dot pattern between them. 0 is off, 6 is a 16-bit console, 3 a very old one";
    }
    "camera and colour" {
        exposure: f32 = 1.0, (0.0, 20.0), "Brightness of the whole picture";
        adapt: f32 = 0.7, (0.0, 1.0), "Turns the picture down when bright things fill it, as an eye does, so that no scene is washed out. 0 keeps the exposure exactly as set";
        tone: Tone = Tone::Film, ANY, "How bright light turns into colours. film: the ACES curve, with strong contrast. natural: soft and lifelike, best for realism. neutral: colours stay as chosen, best for drawn styles. none: hard and digital";
        contrast: f32 = 1.0, (0.3, 2.5), "Difference between dark and light";
        saturation: f32 = 1.0, (0.0, 3.0), "Strength of colours. 0 is black and white";
        warmth: f32 = 0.0, (-2.0, 2.0), "Above 0 is warmer and more orange, below 0 cooler and bluer";
        shadow_tint: Rgb = Rgb::hex(0xffffff), ANY, "Colours the dark parts. White changes nothing, a light blue gives the film look with orange highlights";
        highlight_tint: Rgb = Rgb::hex(0xffffff), ANY, "Colours the bright parts. White changes nothing";
        bloom: f32 = 0.16, (0.0, 2.0), "Glow around bright things. 0.05 is subtle, 0.5 is neon and dreamy";
        halo: f32 = 0.0, (0.0, 2.0), "A soft veil of light that pale things spread over what is darker around them, as in anime films. 0.4 is gentle, 1 is a dream. Bloom is only for what shines";
        sharpness: f32 = 0.0, (0.0, 1.0), "Makes fine detail crisper. 0.4 suits drawn styles, 1 is hard";
        vignette: f32 = 0.75, (0.0, 1.0), "Darker corners of the picture";
        blur: f32 = 0.0, (0.0, 3.0), "Blurs what is not in focus, as a camera does. 0.5 is a photo, 2 makes things look like small models";
        focus: f32 = 0.0, (0.0, 1000.0), "Distance in metres that is sharp. 0 follows whatever is in the middle of the picture";
        grain: f32 = 0.0, (0.0, 2.0), "Film grain";
        lens_fringe: f32 = 0.0, (0.0, 3.0), "Coloured edges towards the corners, as from a cheap lens or a broken screen";
        green_tint: f32 = 0.0, (-1.0, 1.0), "The other half of white balance, next to warmth. Above 0 is greener, below 0 more magenta";
        vibrance: f32 = 0.0, (-1.0, 1.0), "Like saturation, but mostly for pale colours, so strong ones and skin stay natural";
        gamma: f32 = 1.0, (0.5, 2.0), "Brightness of the middle tones, without touching black and white. Above 1 is brighter";
        black_level: f32 = 0.0, (-0.1, 0.1), "Where black begins. Below 0 crushes shadows into pure black, above 0 gives the faded black of old film";
        local_exposure: f32 = 0.0, (0.0, 1.0), "Brightens dark corners and calms bright windows at the same time, as the eye does (local tone mapping). 0.5 is a lot already";
        motion_blur: f32 = 0.0, (0.0, 2.0), "Fast things and quick turns smear as in a film. 0.5 is a film camera. The same at every frame rate";
        lens_flare: f32 = 0.0, (0.0, 2.0), "Ghosts and a ring of light in the lens when something bright is in view";
        lens_streaks: f32 = 0.0, (0.0, 2.0), "Long blue streaks sideways from bright lights, as from the anamorphic lenses of science fiction films";
        lens_dirt: f32 = 0.0, (0.0, 2.0), "Specks and smears on the lens that light up around bright lights";
        lens_distortion: f32 = 0.0, (-1.0, 1.0), "Bends the picture at its edges. Above 0 bulges like a wide lens, below 0 pinches";
        cinema_bars: f32 = 0.0, (0.0, 0.3), "Black bars above and below, as a part of the height each. 0.12 makes a wide screen look like cinema";
    }
}

/// A style as it is kept in a file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    #[serde(default)]
    pub about: String,
    pub environment: Environment,
}

pub struct Style {
    pub name: &'static str,
    pub about: &'static str,
    pub environment: Environment,
}

/// Styles to start from. Projects add their own in the `styles` folder.
pub fn built_in() -> Vec<Style> {
    let day = Environment {
        sky_strength: 1.0,
        sky_top: Rgb::hex(0x2258a8),
        sun_strength: 5.0,
        // Behind the left shoulder of somebody who starts out looking to -Z, so that what they see is lit.
        sun_turn: 128.0,
        sun_height: 40.0,
        ambient_strength: 0.0,
        contrast: 1.1,
        saturation: 1.12,
        mist: Rgb::hex(0x8fa3b8),
        mist_density: 0.002,
        haze: 1.0,
        clouds: 0.45,
        dust: 0.2,
        tone: Tone::Natural,
        vignette: 0.3,
        bloom: 0.08,
        ..Default::default()
    };
    let drawn = Environment {
        light_bands: 2.0,
        texture_detail: 0.0,
        pattern: 0.9,
        reflections: 0.0,
        occlusion: 0.6,
        dust: 0.0,
        tone: Tone::Neutral,
        vignette: 0.0,
        ..day.clone()
    };
    let night = Environment {
        sky_strength: 0.035,
        sky_top: Rgb::hex(0x24407a),
        sky_horizon: Rgb::hex(0x6d7fb0),
        sky_ground: Rgb::hex(0x20242e),
        stars: 0.6,
        clouds: 0.2,
        sun_strength: 0.16,
        sun_color: Rgb::hex(0xb9cdff),
        ..day.clone()
    };
    let style = |name, about, environment| Style { name, about, environment };
    vec![
        style("dark-hall", "Realistic and moody: a dark indoor place lit by its own lamps, with mist and dust. The engine's start look. For dungeons, bunkers and interiors", Environment::default()),
        style("realistic-day", "Lifelike clear daylight with a blue sky, soft clouds and natural colours. For open worlds, simulations and anything that should look like a photo", day.clone()),
        style("golden-hour", "Lifelike low evening sun: long shadows, orange light, blue shade and shafts of light. For cinematic and romantic scenes", Environment {
            sun_turn: 118.0, sun_height: 17.0, sun_strength: 5.5, sun_color: Rgb::hex(0xffa95c), sky_strength: 0.6,
            sky_top: Rgb::hex(0x3f5f98), sky_horizon: Rgb::hex(0xf2b98a), sky_ground: Rgb::hex(0x54433a),
            mist: Rgb::hex(0xb08a70), mist_density: 0.004, haze: 2.0, clouds: 0.5, shafts: 1.6, dust: 0.8,
            shadow_tint: Rgb::hex(0xe4ecff), highlight_tint: Rgb::hex(0xfff3e0), bloom: 0.16, vignette: 0.5, ..day.clone()
        }),
        style("overcast", "Lifelike grey day: soft light without hard shadows, calm colours. For grounded, serious or sad scenes", Environment {
            sky_strength: 1.1, sun_strength: 0.6, sun_softness: 3.0, clouds: 0.9, weathering: 0.7, sky_top: Rgb::hex(0x8d99a6), sky_horizon: Rgb::hex(0xbfc6cb),
            haze: 2.5, saturation: 0.85, wetness: 0.25, ..day.clone()
        }),
        style("moonlit-night", "Lifelike clear night: blue moonlight, stars and deep shadows. Lamps and glowing things stand out", Environment { exposure: 2.0, sun_strength: 0.24, bloom: 0.2, mist: Rgb::hex(0x1c2740), mist_density: 0.008, shafts: 1.6, wetness: 0.2, ..night.clone() }),
        style("rainy-neon", "Wet city night: rain, puddles that mirror every light, glowing colours and haze. For cyberpunk and thrillers. Add coloured lamps and glowing objects", Environment {
            stars: 0.0, clouds: 0.9, sky_top: Rgb::hex(0x2b2850), sky_horizon: Rgb::hex(0x7a4f86), sun_strength: 0.05, wetness: 1.0, rain: 0.8,
            mist: Rgb::hex(0x2a2238), mist_density: 0.03, shafts: 2.0, dust: 0.0, bloom: 0.4, contrast: 1.08, saturation: 1.25,
            shadow_tint: Rgb::hex(0xd6e4ff), highlight_tint: Rgb::hex(0xfff0fa), vignette: 0.6, lens_fringe: 0.4, exposure: 1.3, bounce: 1.3, tone: Tone::Film, ..night.clone()
        }),
        style("winter", "Snow that falls and lies on everything, pale sun and cold colours", Environment {
            snow: 0.8, sun_height: 22.0, sun_strength: 2.6, sun_color: Rgb::hex(0xffe6cc), sky_top: Rgb::hex(0x6e8fb5), sky_horizon: Rgb::hex(0xd6e0ea),
            sky_ground: Rgb::hex(0x9aa6b4), haze: 2.5, mist: Rgb::hex(0xc4d0dc), mist_density: 0.006, warmth: -0.25, saturation: 0.9, dust: 0.0, ..day.clone()
        }),
        style("space", "Hard white sun, black sky full of stars, no air. For planets, stations and ships", Environment {
            sky_strength: 0.004, sky_top: Rgb::hex(0x10131c), sky_horizon: Rgb::hex(0x10131c), sky_ground: Rgb::hex(0x10131c), stars: 1.6, clouds: 0.0,
            sun_strength: 6.0, sun_color: Rgb::hex(0xffffff), sun_softness: 0.02, mist_density: 0.0, haze: 0.0, dust: 0.0, ambient_strength: 0.004, contrast: 1.05, ..day.clone()
        }),
        style("cartoon", "Bright cartoon: clean colours, two steps of light and dark outlines. For family games, comics and anime", Environment {
            outline: 2.4, saturation: 1.25, sky_top: Rgb::hex(0x3d8ee8), sky_horizon: Rgb::hex(0xbfe4ff), sun_strength: 3.2, rim_light: 0.4,
            bounce: 1.2, clouds: 0.35, haze: 0.8, ..drawn.clone()
        }),
        style("anime-2d", "Drawn anime with real light: painted colours, shaped by the sun, soft shadows and lamps, a clear summer sky and a soft glow. For drawn models (flat pictures in layers), with painted clouds and backgrounds", Environment {
            tone: Tone::None, adapt: 0.0, contrast: 1.0, saturation: 1.05, sky_top: Rgb::hex(0x2a78d2), sky_horizon: Rgb::hex(0xc4e6f6), sky_ground: Rgb::hex(0x8fc0de), clouds: 0.0,
            outline: 0.0, sun_strength: 2.6, sun_turn: -60.0, sun_height: 38.0, bloom: 0.12, drawing_light: 1.0, vignette: 0.25, haze: 0.0, mist_density: 0.0, dust: 0.0, grain: 0.0, ..drawn.clone()
        }),
        style("anime", "Like a film from a great animation studio: rich painted colours, tall white clouds, soft warm light and drifting petals. Made for anime characters, which bring their own shading and ink lines", Environment {
            texture_detail: 0.45, pattern: 0.8, weathering: 0.35, light_bands: 0.0, reflections: 0.35, occlusion: 0.8, bounce: 1.5, rim_light: 0.35,
            sky_top: Rgb::hex(0x2a74d8), sky_horizon: Rgb::hex(0xbfe2f6), sun_strength: 4.4, sun_color: Rgb::hex(0xffeccb), sun_height: 38.0, sun_softness: 0.6,
            clouds: 0.22, cloud_towers: 0.8, haze: 1.6, saturation: 1.08, contrast: 1.06, exposure: 0.85, halo: 0.15, sharpness: 0.35, bloom: 0.10, petals: 0.5,
            shadow_tint: Rgb::hex(0xe4e6ff), highlight_tint: Rgb::hex(0xfff8ee), vignette: 0.12, ..drawn.clone()
        }),
        style("dark-anime", "Dark fantasy drawn by anime artists: ruins and rock with real detail and weight, low warm sun, bright warm shade, hazy distance and drifting embers. For figures with ink lines, such as anime-heroine", Environment {
            texture_detail: 0.85, pattern: 0.0, weathering: 0.35, wetness: 0.30, light_bands: 0.0, reflections: 0.8, occlusion: 1.3, bounce: 1.1, rim_light: 0.15,
            sky_strength: 0.85, sky_top: Rgb::hex(0x0f46b2), sky_horizon: Rgb::hex(0x9cbce4), sky_ground: Rgb::hex(0x6a5a54), ambient: Rgb::hex(0xdcc8ac), ambient_strength: 0.55, sun_strength: 5.0, sun_color: Rgb::hex(0xffe7d0), sun_height: 27.0, sun_softness: 0.5,
            clouds: 0.46, cloud_strokes: 0.85, haze: 1.4, saturation: 1.04, contrast: 1.12, exposure: 1.16, bloom: 0.13, halo: 0.08, sharpness: 0.4, embers: 0.7,
            shadow_tint: Rgb::hex(0xfaf2e6), highlight_tint: Rgb::hex(0xfffaf4), vignette: 0.20, ..drawn.clone()
        }),
        style("red-moor", "Dark fantasy under a dead sky, drawn by anime artists: a wide field of blood red grass, black thorns, and great shapes that fade into murky haze. For battlefields and bosses outdoors, with the blocks of the theme red-moor", Environment {
            texture_detail: 0.45, pattern: 0.0, weathering: 0.30, light_bands: 0.0, reflections: 0.6, occlusion: 1.3, bounce: 1.2, rim_light: 0.30,
            sky_strength: 0.58, sky_top: Rgb::hex(0x3a4040), sky_horizon: Rgb::hex(0x74786a), sky_ground: Rgb::hex(0x3c2426), sun_strength: 2.9, sun_color: Rgb::hex(0xffeee0), sun_height: 34.0, sun_softness: 1.0,
            clouds: 0.75, haze: 5.0, mist: Rgb::hex(0x4c4a42), mist_density: 0.010, shafts: 0.4, saturation: 0.92, contrast: 1.12, exposure: 1.10, bloom: 0.26, halo: 0.34, sharpness: 0.4, figure_light: 0.42, embers: 0.75, fire: 1.0, fire_turn: -4.0,
            grass: 0.85, grass_height: 0.42, grass_tip: Rgb::hex(0xb8606a), shadow_tint: Rgb::hex(0xf2f4f2), highlight_tint: Rgb::hex(0xfff8f6), vignette: 0.42, ..drawn.clone()
        }),
        style("crimson-hall", "Dark fantasy by candlelight, drawn by anime artists: a great dark hall in red mist, pale figures that stand out, a soft glow and drifting sparks. For bosses and rituals, with the blocks of the theme dark-hall", Environment {
            texture_detail: 0.30, pattern: 0.0, weathering: 0.12, wetness: 0.10, light_bands: 0.0, reflections: 0.7, occlusion: 1.4, bounce: 1.3, rim_light: 0.35,
            sky_strength: 0.50, sky_top: Rgb::hex(0x595658), sky_horizon: Rgb::hex(0x5c5052), sky_ground: Rgb::hex(0x504c4c), sun_strength: 2.2, sun_color: Rgb::hex(0xffece4), sun_height: 48.0, sun_softness: 1.2,
            clouds: 0.15, haze: 3.5, mist: Rgb::hex(0x4c3e40), mist_density: 0.009, shafts: 0.5, saturation: 1.0, contrast: 1.20, exposure: 1.0, bloom: 0.30, halo: 0.48, sharpness: 0.4, figure_light: 0.45, embers: 0.35,
            shadow_tint: Rgb::hex(0xfdf6f4), highlight_tint: Rgb::hex(0xfff8f6), vignette: 0.40, ..drawn.clone()
        }),
        style("gaslight", "A city at dusk after the rain, half painted: amber sky, teal shade, wet cobbles and hundreds of warm windows. For mysteries and for games with lanes, with the blocks of the theme gaslight", Environment {
            stars: 0.25, clouds: 0.72, cloud_strokes: 0.5, sky_top: Rgb::hex(0x24506a), sky_horizon: Rgb::hex(0xc9a27c), sky_ground: Rgb::hex(0x3a3632), sky_strength: 1.3, ambient: Rgb::hex(0x9ab4bc), ambient_strength: 0.55,
            sun_strength: 2.2, sun_color: Rgb::hex(0xffc08a), sun_turn: -62.0, sun_height: 27.0, sun_softness: 1.5, wetness: 0.4, mist: Rgb::hex(0x5a6a6c), mist_density: 0.003, haze: 1.3,
            shafts: 1.0, dust: 0.2, bloom: 0.12, halo: 0.14, sharpness: 0.4, contrast: 1.06, saturation: 1.12, exposure: 1.4, bounce: 1.3, occlusion: 1.1, texture_detail: 0.6, weathering: 0.45,
            rim_light: 0.45, figure_light: 0.42, shadow_tint: Rgb::hex(0xdcecee), highlight_tint: Rgb::hex(0xfff2e0), vignette: 0.25, tone: Tone::Film, adapt: 0.0, ..day.clone()
        }),
        style("ink-pop", "Like a fashion drawing in ink on a pale page: flat clean tones, no haze, and a line of pure colour beside every figure. Made for characters with the setting drawn at 1, in plain clothes of today", Environment {
            tone: Tone::None, adapt: 0.0, contrast: 1.0, saturation: 1.05, sky_top: Rgb::hex(0xe9ecf2), sky_horizon: Rgb::hex(0xf7f7f9), sky_ground: Rgb::hex(0xeceef4), clouds: 0.0, haze: 0.0, mist_density: 0.0, weathering: 0.0,
            sun_strength: 2.4, sun_color: Rgb::hex(0xffffff), sun_turn: 165.0, sun_height: 42.0, sun_softness: 0.1, exposure: 1.15, ambient: Rgb::hex(0xc4cdea), ambient_strength: 0.45, bloom: 0.0, grain: 0.0, color_edge: 2.4, color_edge_uneven: 0.85, color_edge_left: Rgb::hex(0x3fb4cf), color_edge_right: Rgb::hex(0xc9303f), ..drawn.clone()
        }),
        style("comic-ink", "Black ink on paper: thick lines, hard shadows and few colours. For graphic novels", Environment {
            outline: 4.0, outline_color: Rgb::hex(0x050406), saturation: 0.55, contrast: 1.3, exposure: 1.15, sun_height: 32.0, sun_strength: 4.6, bounce: 1.1, occlusion: 1.2,
            sky_top: Rgb::hex(0xc9a66c), sky_horizon: Rgb::hex(0xf6e6c2), clouds: 0.55, color_levels: 0.0, grain: 0.3, warmth: 0.3, ..drawn.clone()
        }),
        style("hand-painted", "Soft brush strokes, warm light and gentle colours, as in a storybook or a painted fantasy game", Environment {
            exposure: 0.72, paint: 0.65, light_bands: 0.0, texture_detail: 0.45, reflections: 0.35, saturation: 1.2, warmth: 0.25, rim_light: 0.5, bounce: 1.4, occlusion: 0.9,
            sun_color: Rgb::hex(0xffe3b0), sun_height: 32.0, sky_top: Rgb::hex(0x4f86c4), sky_horizon: Rgb::hex(0xf0dcc0), shadow_tint: Rgb::hex(0xe6e2ff),
            bloom: 0.2, haze: 1.8, clouds: 0.6, ..drawn.clone()
        }),
        style("low-poly", "Flat faces in plain colours with soft light and shade. For calm, modern and mobile-like games", Environment {
            facets: true, light_bands: 0.0, reflections: 0.15, saturation: 1.15, sun_strength: 3.4, sun_softness: 1.5, bounce: 1.3, occlusion: 1.2,
            sky_top: Rgb::hex(0x6fb1e8), sky_horizon: Rgb::hex(0xe4f0f4), clouds: 0.35, haze: 1.5, rim_light: 0.25, pattern: 0.7, ..drawn.clone()
        }),
        style("retro-pixel", "Big pixels and few colours with a dot pattern, like a 16-bit console", Environment {
            pixel_size: 5.0, color_levels: 7.0, light_bands: 0.0, texture_detail: 0.5, saturation: 1.3, contrast: 1.1, reflections: 0.2, clouds: 0.4, ..drawn.clone()
        }),
        style("noir", "Black and white film: strong contrast, mist, grain and hard lamps. For crime and mystery", Environment {
            exposure: 1.15, saturation: 0.0, contrast: 1.3, grain: 0.6, mist_density: 0.03, mist: Rgb::hex(0x2c2c2c), shafts: 2.2, vignette: 1.0, wetness: 0.35,
            sky_strength: 0.03, sky_top: Rgb::hex(0x30343c), sky_horizon: Rgb::hex(0x8a8e96), sun_strength: 0.45, sun_turn: 110.0, sun_height: 28.0, clouds: 0.6, ..Default::default()
        }),
        style("horror", "Sickly, dark and foggy, with little colour and heavy corners", Environment {
            exposure: 0.8, mist_density: 0.05, mist: Rgb::hex(0x26302a), saturation: 0.5, sun_strength: 0.12, sun_turn: 60.0, sun_height: 24.0, sun_color: Rgb::hex(0xc8e8d0), clouds: 0.8, weathering: 1.0, wetness: 0.3, contrast: 1.15, occlusion: 2.0, grain: 0.7, vignette: 1.0, lens_fringe: 0.5,
            shadow_tint: Rgb::hex(0xe0f5e6), highlight_tint: Rgb::hex(0xf4ffe4), dust: 1.6, sky_strength: 0.012, sky_top: Rgb::hex(0x3a4a48), sky_horizon: Rgb::hex(0x5c6c64),
            ..Default::default()
        }),
        style("dreamy-pastel", "Pale, glowing and soft, with blurred distance. For cosy, magical and wellness games", Environment {
            exposure: 0.72, light_bands: 0.0, texture_detail: 0.35, reflections: 0.4, sun_softness: 3.0, sun_strength: 2.6, sun_color: Rgb::hex(0xffe0d8), sky_top: Rgb::hex(0xa9b8ee),
            sky_horizon: Rgb::hex(0xffdfe6), sky_strength: 1.3, saturation: 1.0, contrast: 0.95, bloom: 0.5, blur: 0.12, haze: 2.5, bounce: 1.5, occlusion: 0.7,
            warmth: 0.2, rim_light: 0.3, clouds: 0.5, ..drawn
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_styles_are_valid_and_all_different() {
        let all = built_in();
        for (i, s) in all.iter().enumerate() {
            s.environment.check().unwrap_or_else(|e| panic!("{}: {e}", s.name));
            assert!(crate::assets::plain_name(s.name).is_ok());
            assert!(!all[..i].iter().any(|o| o.name == s.name || o.environment == s.environment), "{}", s.name);
        }
    }

    #[test]
    fn every_setting_is_explained() {
        let mut e = Environment::default();
        let count = e.all().len();
        let fields = json!(e).as_object().unwrap().len();
        assert_eq!(count, fields);
        assert!(e.all().iter().all(|s| s.about.len() > 9), "a description is missing");
    }
}

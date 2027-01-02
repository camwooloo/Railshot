//! What the start window offers: the jobs, themes and feelings of the three dials, and the sentences they make.

use crate::look::icon;

pub struct Theme {
    /// Its picture, and the graphics style of the engine with the same name.
    pub id: &'static str,
    pub name: &'static str,
    pub ask: &'static str,
}

const fn theme(id: &'static str, name: &'static str, ask: &'static str) -> Theme {
    Theme { id, name, ask }
}

pub const THEMES: [Theme; 16] = [
    theme("red-moor", "Red moor", "Make a field of red grass below black cliffs. Put a silver-haired wanderer in it who can run, strike and cast a spell."),
    theme("rainy-neon", "Rainy neon", "Make a wet city street at night with neon in every puddle. Hide five keys, and open the last door when I have them all."),
    theme("anime", "Anime", "Make a shrine hill with cherry trees and a heroine in armour. Wind in the grass, petals in the air, calm music."),
    theme("crimson-hall", "Crimson hall", "Make a candlelit hall with a pale queen in a thorned crown. Slow choir music, and a gate that opens when she falls."),
    theme("winter", "Winter", "Make a snowy village with coins on the rooftops, warm light in the windows and soft bells."),
    theme("retro-pixel", "Retro pixel", "Make a side view game with big pixels, coins, springs and crumbling platforms, and three checkpoints."),
    theme("horror", "Horror", "Make an old dungeon that feels wrong. Thick fog, weak torches, steps behind me, and only one way out."),
    theme("space", "Space", "Make a moon base with low gravity. The reactor is off, and I have to find three power cells to start it."),
    theme("golden-hour", "Golden hour", "Make a village on a warm autumn evening, with long shadows and the lamps coming on. Let me help three people there."),
    theme("summer-road", "Drawn 2D", "Make a drawn seaside road in 2D. A girl with long blue hair runs past cherry trees while day turns to dusk."),
    theme("hand-painted", "Hand painted", "Make a forest clearing seen from above, in soft brush strokes, with creatures that guard the campfire."),
    theme("low-poly", "Low poly", "Make floating islands in flat, plain colours. Long jumps, soft landings, and a flag on the last one."),
    theme("noir", "Noir", "Make a street that looks like an old black and white film, with rain and one lit window. Let me follow a stranger."),
    theme("comic-ink", "Comic ink", "Make a town drawn in black ink like a comic, where only the signs are red. Let me climb to the highest roof."),
    theme("dreamy-pastel", "Dreamy pastel", "Make pale, glowing islands in the clouds with slow music, and nothing that can hurt me."),
    theme("cartoon", "Cartoon", "Make a cheerful meadow with bricks to hit, coins to collect and three creatures to jump on."),
];

pub struct Job {
    pub name: &'static str,
    pub about: &'static str,
    pub icon: &'static str,
}

pub const JOBS: [Job; 6] = [
    Job { name: "A whole game", about: "From one sentence to something you can play", icon: icon::GAMES },
    Job { name: "A character", about: "Face, hair, outfit and fight moves", icon: icon::PEOPLE },
    Job { name: "A new look", about: "Any of 23 styles, or your own words", icon: icon::LOOK },
    Job { name: "Music and sounds", about: "Every note written in the studio", icon: icon::MUSIC },
    Job { name: "Rules", about: "Doors, keys, enemies, spells", icon: icon::SCRIPT },
    Job { name: "A test run", about: "It plays your levels and reports back", icon: icon::TESTS },
];

pub const FEELINGS: [(&str, &str); 8] = [
    ("Calm", icon::WIND),
    ("Tense", icon::SPARK),
    ("Funny", icon::SMILE),
    ("Sad", icon::RAIN),
    ("Fast", icon::SPEED),
    ("Eerie", icon::FOG),
    ("Cosy", icon::SUN),
    ("Epic", icon::STAR),
];

/// The sentence for the three dials.
pub fn sentence(job: usize, theme: usize, feeling: usize) -> String {
    let t = &THEMES[theme];
    let n = if t.id == "summer-road" { "drawn 2D".into() } else { t.name.to_lowercase() };
    let f = FEELINGS[feeling].0.to_lowercase();
    match job {
        0 => format!("{} Make it feel {f}.", t.ask),
        1 => format!("Make a hero who fits my {n} level, with hair and cloth that move. They should seem {f}."),
        2 => format!("Give my scene the {n} look and keep everything where it is. Make it feel {f}."),
        3 => format!("Write music for my {n} level that changes when there is danger. Make it {f}."),
        4 => format!("In my {n} level, hide three things to find, and open the way out when I have them. Keep it {f}."),
        _ => format!("Play my {n} level from start to end. Tell me where I get stuck, and if it feels {f}."),
    }
}

/// The tools at the left. Each opens a page with what a person can do and what to ask an AI tool for.
pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub icon: &'static str,
    pub asks: [&'static str; 3],
}

pub const TOOLS: [Tool; 18] = [
    Tool {
        name: "Scene",
        title: "Build a scene",
        about: "Place things, light them and walk around in them.",
        icon: icon::SCENE,
        asks: ["Build a village with a well, a bakery and rooftops I can climb.", "Move the tower back and put a path in front of it.", "Hide three coins where you have to jump."],
    },
    Tool {
        name: "Land",
        title: "Shape the land",
        about: "Mountains, valleys and roads, sculpted with a brush or made at once.",
        icon: icon::LAND,
        asks: ["Make a green valley with mountains all around it.", "Lead a road from the village over the hill.", "Cover the slopes with pine trees and rocks."],
    },
    Tool {
        name: "Characters",
        title: "Make someone",
        about: "Faces, hair, outfits and moves, all made by the engine.",
        icon: icon::PEOPLE,
        asks: ["Make a tall knight with a scarred face and short silver hair.", "Give the hero a torn red cape that moves in the wind.", "Make a baker who gives me a quest."],
    },
    Tool {
        name: "Motions",
        title: "Animate somebody",
        about: "Over 200 movements to choose, change, join and give to anyone with arms and legs.",
        icon: icon::MOTION,
        asks: ["Give my hero a heavier walk that leans ahead a little.", "Make a vault over low walls that goes on into a sprint.", "Let the guard look around and scratch their head while waiting."],
    },
    Tool {
        name: "Looks",
        title: "Change the look",
        about: "The same scene can be a film, a comic or a cartoon.",
        icon: icon::LOOK,
        asks: ["Make this look like a cosy autumn evening.", "Make it night, with fog and one warm lamp.", "Try three looks and show me a picture of each."],
    },
    Tool {
        name: "Graphics",
        title: "Tune the graphics",
        about: "Materials, light, shadows and lenses, as in high-end games.",
        icon: icon::GRAPHICS,
        asks: ["Give this scene the best graphics my PC can run.", "Turn on ambient occlusion, motion blur and lens flares.", "Use plain materials in this game, without PBR."],
    },
    Tool {
        name: "Blocks",
        title: "Use building blocks",
        about: "About 90 ready-made houses, trees, walls and lamps.",
        icon: icon::BLOCKS,
        asks: ["Build a tower with stairs inside, five floors high.", "Wall the village in, with one gate.", "Make a wooden bridge over the river."],
    },
    Tool {
        name: "Assets",
        title: "Find real things",
        about: "Thousands of detailed objects from NVIDIA's SimReady collection, with doors, drawers and arms that move.",
        icon: icon::BOX,
        asks: ["Furnish my workshop with real tools and shelves.", "Find a robot arm and let it wave at the player.", "Put a cabinet here whose drawers I can open."],
    },
    Tool {
        name: "Effects",
        title: "Make it burn",
        about: "Fire, smoke, magic and explosions, made of layers that you design.",
        icon: icon::SPARK,
        asks: ["Make a blue fire with slow sparks for the temple.", "Design an ice explosion for my strongest spell.", "Let leaves swirl up wherever the hero lands."],
    },
    Tool {
        name: "Weapons",
        title: "Dress the weapons",
        about: "Skins that move and shine, charms, banners and voices, for games with weapons.",
        icon: icon::WEAPONS,
        asks: ["Make a skin of ice that blooms when I look at it.", "Hang a little cat on my rifle.", "Let the last knock-out end in a storm of petals."],
    },
    Tool {
        name: "Menus",
        title: "Design menus and displays",
        about: "Title screens, settings, health bars and inventories.",
        icon: icon::MENUS,
        asks: ["Make a title screen that fits my game, with a big Play button.", "Show hearts at the top left, and a coin counter beside them.", "Make an inventory with 24 places that opens with I."],
    },
    Tool {
        name: "Cutscenes",
        title: "Film a cutscene",
        about: "A camera, people who walk, act and speak, on one timeline.",
        icon: icon::FILM,
        asks: ["Make an intro that shows the village from above, then my hero at the gate.", "Let the guard walk up, wave and say: you are late.", "Cut closer to her face when she speaks, and shake the camera a little."],
    },
    Tool {
        name: "Music",
        title: "Make it sound good",
        about: "Instruments, notes and a mixer, right in the engine.",
        icon: icon::MUSIC,
        asks: ["Write a slow piano piece that grows when a fight starts.", "Make a heavier sound for each strike.", "Make the village calmer and the last fight louder."],
    },
    Tool {
        name: "Controls",
        title: "Choose the buttons",
        about: "Keys and gamepad buttons for everything a player does, and saved games.",
        icon: icon::KEYS,
        asks: ["Let me dodge with C, and with B on a gamepad.", "Save the game at every campfire.", "Load my last save and open the gate that is stuck."],
    },
    Tool {
        name: "Roblox",
        title: "Make a Roblox game",
        about: "Build the map and write the scripts here, try it out, and get a real Roblox place.",
        icon: icon::CUBE,
        asks: ["Make a Roblox obby with ten stages that get harder.", "Turn my open scene into a Roblox game with coins and a shop.", "Find out why my Roblox script doesn't open the door."],
    },
    Tool {
        name: "Unreal",
        title: "Move from Unreal",
        about: "Bring your own Unreal Engine game here, with its levels, models, materials and lights.",
        icon: icon::IMPORT,
        asks: ["Bring my Unreal game into this project and show me its first level.", "Read the code of my Unreal game and write its rules for Railshot.", "Make the light of this level look as it did in Unreal."],
    },
    Tool {
        name: "Shooter",
        title: "Play a tactical shooter",
        about: "Aim, movement, bots, drills and skins, with maps from a folder on your PC.",
        icon: icon::SPEED,
        asks: ["Open the shooter and walk from one site to the other.", "Play the first drill and tell me how many bots I missed.", "Make a drill for the last map I played."],
    },
    Tool {
        name: "AI tests",
        title: "Have it tested",
        about: "AI plays your game in the background, while you watch or do something else.",
        icon: icon::TESTS,
        asks: ["Play all my levels and tell me where you get stuck.", "Try to fall out of the map in twelve places.", "Check that the last fight can be won."],
    },
];

pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

pub const GAMES: [Game; 15] = [
    Game { id: "village-quest", name: "Village quest", about: "Third person" },
    Game { id: "neon-city", name: "Neon city", about: "First person" },
    Game { id: "side-platformer", name: "Side platformer", about: "Side view" },
    Game { id: "top-down-forest", name: "Top-down forest", about: "From above" },
    Game { id: "sky-islands", name: "Sky islands", about: "Climbing" },
    Game { id: "dungeon-escape", name: "Dungeon escape", about: "Underground" },
    Game { id: "moon-base", name: "Moon base", about: "Low gravity" },
    Game { id: "shrine-hill", name: "Shrine hill", about: "Anime" },
    Game { id: "ember-ruins", name: "Ember ruins", about: "Anime" },
    Game { id: "wild-valley", name: "Wild valley", about: "Open world" },
    Game { id: "raider-keep", name: "Raider keep", about: "Fights" },
    Game { id: "rooftop-run", name: "Rooftop run", about: "Fast movement" },
    Game { id: "gaslight-lanes", name: "Gaslight lanes", about: "Lanes and champions" },
    Game { id: "target-town", name: "Target town", about: "Weapons" },
    Game { id: "terracotta", name: "Terracotta", about: "Map for two teams" },
];

/// The graphics styles that have a picture.
pub const LOOKS: [(&str, &str); 20] = [
    ("realistic-day", "Realistic day"),
    ("golden-hour", "Golden hour"),
    ("overcast", "Overcast"),
    ("moonlit-night", "Moonlit night"),
    ("rainy-neon", "Rainy neon"),
    ("winter", "Winter"),
    ("anime", "Anime"),
    ("dark-anime", "Dark anime"),
    ("crimson-hall", "Crimson hall"),
    ("dark-hall", "Dark hall"),
    ("horror", "Horror"),
    ("space", "Space"),
    ("cartoon", "Cartoon"),
    ("hand-painted", "Hand painted"),
    ("low-poly", "Low poly"),
    ("comic-ink", "Comic ink"),
    ("noir", "Noir"),
    ("gaslight", "Gaslight"),
    ("retro-pixel", "Retro pixel"),
    ("dreamy-pastel", "Dreamy pastel"),
];

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        pub fn jpg(name: &str) -> Option<&'static [u8]> {
            Some(match name {
                $($name => include_bytes!(concat!("../art/themes/", $name, ".jpg")),)*
                _ => return None,
            })
        }
    };
}

pictures!(
    "red-moor", "rainy-neon", "anime", "crimson-hall", "winter", "retro-pixel", "horror", "space", "golden-hour", "summer-road", "hand-painted",
    "low-poly", "noir", "comic-ink", "dreamy-pastel", "cartoon", "realistic-day", "overcast", "moonlit-night", "dark-anime", "dark-hall",
    "village-quest", "neon-city", "side-platformer", "top-down-forest", "sky-islands", "dungeon-escape", "moon-base", "shrine-hill", "ember-ruins", "raider-keep", "wild-valley", "rooftop-run", "target-town", "terracotta", "gaslight-lanes",
    "fallen-keep", "fallen-keep-red", "summer-road-dusk", "landing-bay", "gaslight",
);

/// The scenes that come with Railshot and have a picture.
pub const SCENES: [&str; 7] = ["red-moor", "crimson-hall", "summer-road", "fallen-keep", "fallen-keep-red", "summer-road-dusk", "landing-bay"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_on_offer_has_a_picture() {
        let names = THEMES.iter().map(|t| t.id).chain(GAMES.iter().map(|g| g.id)).chain(LOOKS.iter().map(|l| l.0)).chain(SCENES);
        for n in names {
            assert!(jpg(n).is_some_and(|j| image::load_from_memory(j).is_ok()), "{n}");
        }
    }

    #[test]
    fn sentences_read_well() {
        assert_eq!(sentence(1, 9, 7), "Make a hero who fits my drawn 2D level, with hair and cloth that move. They should seem epic.");
        for job in 0..JOBS.len() {
            for theme in 0..THEMES.len() {
                assert!(sentence(job, theme, 0).len() < 230);
            }
        }
    }
}

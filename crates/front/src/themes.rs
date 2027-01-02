//! What the start window offers: the jobs, themes and feelings of the three dials, and the sentences they make.

use crate::look::icon;

/// What stands in the middle of a dial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Icon(&'static str),
    /// One of the pictures below.
    Picture(&'static str),
    /// One of the ready characters, from the left.
    Cast(usize),
}

/// One thing that a dial can point at.
pub struct Choice {
    pub name: &'static str,
    /// How a sentence says it.
    pub words: &'static str,
    /// A whole sentence that goes with it.
    pub rule: &'static str,
    /// The starter game that comes closest to it.
    pub game: &'static str,
    pub face: Face,
}

const fn say(name: &'static str, words: &'static str, icon: &'static str) -> Choice {
    Choice { name, words, rule: "", game: "", face: Face::Icon(icon) }
}
const fn theme(id: &'static str, name: &'static str, words: &'static str) -> Choice {
    Choice { name, words, rule: "", game: "", face: Face::Picture(id) }
}
const fn kind(game: &'static str, name: &'static str, words: &'static str, rule: &'static str) -> Choice {
    Choice { name, words, rule, game, face: Face::Picture(game) }
}
const fn cast(i: usize, name: &'static str, words: &'static str) -> Choice {
    Choice { name, words, rule: "", game: "", face: Face::Cast(i) }
}

pub static THEMES: [Choice; 23] = [
    theme("red-moor", "Red moor", "a field of red grass below black cliffs"),
    theme("rainy-neon", "Rainy neon", "a wet city at night, with neon in every puddle"),
    theme("ink-pop", "Ink pop", "a bright street drawn in bold ink, with coloured edges"),
    theme("anime", "Anime", "a shrine hill full of cherry trees"),
    theme("gaslight", "Gaslight", "an old city under gas lamps"),
    theme("crimson-hall", "Crimson hall", "a candlelit hall with a thorned throne"),
    theme("dark-anime", "Dark anime", "golden ruins under a heavy sky"),
    theme("golden-hour", "Golden hour", "a village on a warm autumn evening"),
    theme("moonlit-night", "Moonlit night", "a sleeping town under the moon"),
    theme("winter", "Winter", "a snowy village with warm windows"),
    theme("horror", "Horror", "a dungeon that feels wrong"),
    theme("dark-hall", "Dark hall", "a hall of torches and deep shadows"),
    theme("space", "Space", "a moon base with low gravity"),
    theme("realistic-day", "Realistic day", "a market town on a clear day"),
    theme("overcast", "Overcast", "a stone town under grey clouds"),
    theme("hand-painted", "Hand painted", "floating woods in soft brush strokes"),
    theme("low-poly", "Low poly", "floating islands in flat colours"),
    theme("comic-ink", "Comic ink", "a town in black ink where only the signs are red"),
    theme("noir", "Noir", "an old black and white film street in the rain"),
    theme("summer-road", "Drawn 2D", "a drawn seaside road in 2D"),
    theme("dreamy-pastel", "Dreamy pastel", "pale islands in glowing clouds"),
    theme("cartoon", "Cartoon", "a cheerful meadow full of bricks and coins"),
    theme("retro-pixel", "Retro pixel", "a world of big pixels"),
];

pub static KINDS: [Choice; 12] = [
    kind("wild-valley", "Open world", "an open world", "Let me see far, climb anything and find three secrets."),
    kind("terracotta", "Tac shooter", "a tactical shooter", "Rounds or deathmatch, and corners that reward good aim."),
    kind("rune-vale", "Classic MOBA", "a classic MOBA seen from above", "Three lanes, a jungle, last hits for gold and five champions on each side."),
    kind("gaslight-lanes", "Street MOBA", "a MOBA played from behind the hero", "Three lanes, towers, troops and five champions on each side."),
    kind("rooftop-run", "Fast movement", "a fast movement game", "Dashes, slides and wall jumps that flow into each other."),
    kind("raider-keep", "Sword fights", "a game of hard sword fights", "Enemies read my moves, and one great foe waits at the end."),
    kind("village-quest", "Adventure", "an adventure", "Let me help three people who live there."),
    kind("dungeon-escape", "Escape", "an escape game", "Hide the keys, and leave only one way out."),
    kind("sky-islands", "Climbing", "a climbing game", "Long jumps, soft landings and a flag at the top."),
    kind("side-platformer", "Side view", "a side view platformer", "Springs, coins and three checkpoints."),
    kind("top-down-forest", "From above", "a game seen from above", "Creatures guard the campfire."),
    kind("neon-city", "First person", "a first person mystery", "Five doors, five keys, and nobody tells me why."),
];

static HEROES: [Choice; 12] = [
    theme("crimson-hall", "Wanderer", "a silver-haired wanderer in a torn red cape"),
    cast(0, "Street runner", "a red-haired street runner with headphones"),
    cast(1, "Breach lead", "a calm breach lead in a vest"),
    cast(2, "Point guard", "a point guard with white hair"),
    cast(3, "Night owl", "a hooded night owl"),
    cast(4, "Storm courier", "a storm courier in a long coat"),
    cast(5, "Ink witch", "an ink witch"),
    cast(6, "Lamplighter", "a painted lamplighter"),
    cast(7, "Beekeeper", "a painted beekeeper"),
    cast(8, "Bellfounder", "a huge, painted bellfounder"),
    cast(9, "Ratcatcher", "a small, hunched ratcatcher"),
    cast(11, "Kite flyer", "a young kite flyer with paper wings"),
];

pub static FEELINGS: [Choice; 8] = [
    say("Calm", "calm", icon::WIND),
    say("Tense", "tense", icon::SPARK),
    say("Funny", "funny", icon::SMILE),
    say("Sad", "sad", icon::RAIN),
    say("Fast", "fast", icon::SPEED),
    say("Eerie", "eerie", icon::FOG),
    say("Cosy", "cosy", icon::SUN),
    say("Epic", "epic", icon::STAR),
];

static DRAWN: [Choice; 5] = [
    theme("anime", "Anime", "an anime character"),
    theme("ink-pop", "Ink pop", "a character in bold ink with coloured edges"),
    cast(7, "Painted hero", "a painted hero with brush strokes"),
    theme("summer-road", "Drawn 2D", "a drawn 2D character"),
    theme("ember-ruins", "Dark anime", "a dark anime character"),
];
static HAIR: [Choice; 5] = [
    say("Long and silver", "long silver hair", icon::HAIR),
    say("Short and wild", "short, wild black hair", icon::SPARK),
    say("Red bob", "a red bob", icon::SUN),
    say("Braids", "long dark braids", icon::TUBE),
    say("Blue and windy", "blue hair that never sits still", icon::WIND),
];
static CLOTHES: [Choice; 6] = [
    say("Light armour", "light armour over dark cloth", icon::SHIELD),
    say("Long coat", "a long coat that swings", icon::SHIRT),
    say("Streetwear", "a loose tee and baggy trousers", icon::BODY),
    say("Robe", "a robe with gold edges", icon::WIND),
    say("Torn cape", "a torn red cape", icon::FOG),
    say("Flight suit", "a worn flight suit", icon::GLOBE),
];
static LIGHTS: [Choice; 5] = [
    say("Evening", "a low evening sun", icon::SUN),
    say("Night", "moonlight and one warm lamp", icon::MOON),
    say("Noon", "bright noon light", icon::GLOBE),
    say("Storm", "a storm rolling in", icon::RAIN),
    say("Mist", "thick morning mist", icon::FOG),
];
static DETAIL: [Choice; 3] = [
    say("Best for my PC", "the best graphics my PC can run", icon::SPEED),
    say("Film", "soft motion, flares and film bars", icon::FILM),
    say("Very fast", "as many frames as possible", icon::PLAY),
];
static TUNES: [Choice; 4] = [
    say("Music", "music that changes when there is danger", icon::MUSIC),
    say("One theme", "one theme that people remember", icon::STAR),
    say("Steps and hits", "sounds for every step and hit", icon::BODY),
    say("The place", "quiet sounds of the place itself", icon::WIND),
];
static INSTRUMENTS: [Choice; 5] = [
    say("Piano", "a slow piano", icon::MUSIC),
    say("Strings", "low strings", icon::TUBE),
    say("Choir", "a dark choir", icon::PEOPLE),
    say("Synths", "warm synths", icon::GRAPHICS),
    say("Drums", "heavy drums", icon::BALL),
];
static GOALS: [Choice; 4] = [
    say("Find keys", "hide five keys, and open the last door when I have them", icon::LOCK),
    say("Survive", "let me hold out for ten minutes", icon::SHIELD),
    say("Race", "time my run and keep the best one", icon::SPEED),
    say("Save people", "let me bring three people home", icon::PEOPLE),
];
static DANGERS: [Choice; 4] = [
    say("Nothing", "nothing can hurt me", icon::SUN),
    say("Guards", "guards walk around and can hear me", icon::EYE),
    say("A hunter", "one hunter never stops looking for me", icon::MOTION),
    say("The fall", "only falling can end it", icon::LOWER),
];
static CHECKS: [Choice; 4] = [
    say("Start to end", "Play it from start to end and tell me where you get stuck", icon::PLAY),
    say("Find holes", "Try to fall out of the map in twelve places", icon::SEARCH),
    say("Last fight", "Check that the last fight can be won", icon::SHIELD),
    say("Speed", "Find the places where it runs slowest", icon::SPEED),
];

/// The names of the dials that say what a picture should show, the most telling first.
pub const SHOWN: [&str; 3] = ["Theme", "Drawn as", "Kind of game"];

pub struct Dial {
    pub name: &'static str,
    pub all: &'static [Choice],
}
const fn dial(name: &'static str, all: &'static [Choice]) -> Dial {
    Dial { name, all }
}

pub struct Job {
    pub name: &'static str,
    pub about: &'static str,
    pub icon: &'static str,
    pub dials: &'static [Dial],
    /// A number in braces is what that dial points at, and {rule} the sentence that goes with the first.
    sentence: &'static str,
}

const KIND: Dial = dial("Kind of game", &KINDS);
const THEME: Dial = dial("Theme", &THEMES);
const FEELING: Dial = dial("Feeling", &FEELINGS);

pub static JOBS: [Job; 6] = [
    Job { name: "A whole game", about: "From one sentence to something you can play", icon: icon::GAMES, dials: &[KIND, THEME, dial("Hero", &HEROES), FEELING], sentence: "Make {0} in {1}. I play {2}. {rule} Make it feel {3}." },
    Job { name: "A character", about: "Face, hair, outfit and fight moves", icon: icon::PEOPLE, dials: &[dial("Drawn as", &DRAWN), dial("Hair", &HAIR), dial("Clothes", &CLOTHES), dial("Nature", &FEELINGS)], sentence: "Make {0} with {1}, wearing {2}. Hair and cloth move in the wind. They should seem {3}." },
    Job { name: "A new look", about: "Any of 23 themes, or your own words", icon: icon::LOOK, dials: &[THEME, dial("Light", &LIGHTS), dial("Graphics", &DETAIL), FEELING], sentence: "Make my scene look like {0}, and keep everything where it is. Give it {1} and {2}. Make it feel {3}." },
    Job { name: "Music and sounds", about: "Every note written in the studio", icon: icon::MUSIC, dials: &[dial("Write", &TUNES), THEME, dial("Sound", &INSTRUMENTS), FEELING], sentence: "Write {0}, for {1}. Build it around {2}. Make it {3}." },
    Job { name: "Rules", about: "Doors, keys, enemies, spells", icon: icon::SCRIPT, dials: &[KIND, dial("Goal", &GOALS), dial("Danger", &DANGERS), FEELING], sentence: "In my level, which is {0}, {1}. Make sure that {2}. Keep it {3}." },
    Job { name: "A test run", about: "It plays your levels and reports back", icon: icon::TESTS, dials: &[dial("Check", &CHECKS), KIND, FEELING], sentence: "{0}. It is {1} and should feel {2}, so tell me where it doesn't." },
];

/// The sentence in pieces, each with the number of the dial that it comes from.
pub fn sentence(job: &Job, chosen: &[usize]) -> Vec<(Option<usize>, &'static str)> {
    let mut all = vec![];
    let of = |i: usize| &job.dials[i].all[chosen[i]];
    for (i, part) in job.sentence.split('{').enumerate() {
        let (hole, rest) = if i == 0 { ("", part) } else { part.split_once('}').unwrap_or(("", part)) };
        match hole {
            "" => {}
            "rule" => all.push((None, of(0).rule)),
            n => all.extend(n.parse().ok().map(|n| (Some(n), of(n).words))),
        }
        all.push((None, rest));
    }
    all.retain(|p| !p.1.is_empty());
    all
}

/// Something new that has a picture, by the bold words in the notes of its version.
pub struct Novelty {
    pub title: &'static str,
    pub about: &'static str,
    pub picture: &'static str,
    /// What a press opens: a starter game, or a page by its name.
    pub opens: &'static str,
}
const fn novelty(title: &'static str, about: &'static str, picture: &'static str, opens: &'static str) -> Novelty {
    Novelty { title, about, picture, opens }
}
pub const NEWS: [Novelty; 5] = [
    novelty("Motions", "Over 200 movements for anybody", "news-motions", "motions"),
    novelty("Lane battles", "Play the starter game Gaslight lanes", "gaslight-lanes", "gaslight-lanes"),
    novelty("Fast movement", "Dash, slide and grapple over rooftops", "rooftop-run", "rooftop-run"),
    novelty("Bold ink", "Strong lines and coloured edges", "ink-pop", "characters"),
    novelty("Weapons", "Hold and fire them in Target town", "target-town", "target-town"),
];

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
        name: "Map",
        title: "Draw a map",
        about: "Paint a plan from above, and a whole place with walls, stairs and doors grows beside it.",
        icon: icon::MAP,
        asks: ["Make a small dungeon with a locked gate, three coins and a boss at the end.", "Draw a fair map for two teams with two goals and a raised middle.", "The way to goal B is too long, open a shortcut."],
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
        name: "UI",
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
        name: "Scripts",
        title: "Write the rules",
        about: "Scripts for your game, with mistakes marked as you type. Roblox's own scripts too.",
        icon: icon::SCRIPT,
        asks: ["Let the gate open when the player has three keys.", "Make a Roblox obby with ten stages that get harder.", "Find out why my script doesn't open the door."],
    },
    Tool {
        name: "Unreal",
        title: "Move from Unreal",
        about: "Bring your own Unreal Engine game here, with its levels, models, materials and lights.",
        icon: icon::IMPORT,
        asks: ["Bring my Unreal game into this project and show me its first level.", "Read the code of my Unreal game and write its rules for Railshot.", "Make the light of this level look as it did in Unreal."],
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

pub const GAMES: [Game; 20] = [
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
    Game { id: "rune-vale", name: "Rune vale", about: "MOBA from above" },
    Game { id: "target-town", name: "Target town", about: "Weapons" },
    Game { id: "terracotta", name: "Terracotta", about: "Tactical shooter" },
    Game { id: "roblox-obby", name: "Obby", about: "For Roblox" },
    Game { id: "roblox-tycoon", name: "Tycoon", about: "For Roblox" },
    Game { id: "roblox-falling-tiles", name: "Falling tiles", about: "For Roblox" },
    Game { id: "roblox-coin-park", name: "Coin park", about: "For Roblox" },
];

/// The graphics styles that have a picture.
pub const LOOKS: [(&str, &str); 21] = [
    ("realistic-day", "Realistic day"),
    ("golden-hour", "Golden hour"),
    ("overcast", "Overcast"),
    ("moonlit-night", "Moonlit night"),
    ("rainy-neon", "Rainy neon"),
    ("winter", "Winter"),
    ("ink-pop", "Ink pop"),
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
                "news-motions" => include_bytes!("../art/news/motions.jpg"),
                _ => return None,
            })
        }
        /// The names of all pictures.
        pub const PICTURES: &[&str] = &[$($name),*];
    };
}
/// The ready characters side by side, each as wide as the picture is high.
pub const CAST: &[u8] = include_bytes!("../../engine/art/cast.jpg");
pub const IN_CAST: usize = 13;

pictures!(
    "roblox-obby", "roblox-tycoon", "roblox-falling-tiles", "roblox-coin-park",
    "red-moor", "rainy-neon", "anime", "crimson-hall", "winter", "retro-pixel", "horror", "space", "golden-hour", "summer-road", "hand-painted",
    "low-poly", "noir", "comic-ink", "dreamy-pastel", "cartoon", "realistic-day", "overcast", "moonlit-night", "dark-anime", "dark-hall",
    "village-quest", "neon-city", "side-platformer", "top-down-forest", "sky-islands", "dungeon-escape", "moon-base", "shrine-hill", "ember-ruins", "raider-keep", "wild-valley", "rooftop-run", "target-town", "terracotta", "gaslight-lanes", "rune-vale",
    "fallen-keep", "fallen-keep-red", "summer-road-dusk", "landing-bay", "gaslight", "ink-pop",
);

/// The scenes that come with Railshot and have a picture.
pub const SCENES: [&str; 7] = ["red-moor", "crimson-hall", "summer-road", "fallen-keep", "fallen-keep-red", "summer-road-dusk", "landing-bay"];

#[cfg(test)]
mod tests {
    use super::*;

    fn every_choice() -> impl Iterator<Item = &'static Choice> {
        JOBS.iter().flat_map(|j| j.dials).flat_map(|d| d.all)
    }

    #[test]
    fn everything_on_offer_has_a_picture() {
        let faces = every_choice().filter_map(|c| if let Face::Picture(p) = c.face { Some(p) } else { None });
        for n in faces.chain(GAMES.iter().map(|g| g.id)).chain(LOOKS.iter().map(|l| l.0)).chain(SCENES).chain(NEWS.iter().map(|n| n.picture)) {
            assert!(jpg(n).is_some_and(|j| image::load_from_memory(j).is_ok()), "{n}");
        }
        let all = image::load_from_memory(CAST).unwrap();
        assert_eq!(all.width(), all.height() * IN_CAST as u32);
        assert!(every_choice().all(|c| !matches!(c.face, Face::Cast(i) if i >= IN_CAST)));
    }

    #[test]
    fn every_look_with_a_picture_is_a_theme() {
        for (id, _) in LOOKS {
            assert!(THEMES.iter().any(|t| t.face == Face::Picture(id)), "{id}");
        }
    }

    #[test]
    fn games_that_dials_and_news_lead_to_are_there() {
        let games = |id: &str| GAMES.iter().any(|g| g.id == id);
        assert!(KINDS.iter().all(|k| games(k.game)));
        assert!(NEWS.iter().all(|n| games(n.opens) || crate::home::Desk::find(n.opens).is_some()));
    }

    #[test]
    fn sentences_read_well() {
        let whole = |job: usize, chosen: &[usize]| sentence(&JOBS[job], chosen).iter().map(|p| p.1).collect::<String>();
        assert_eq!(whole(0, &[3, 4, 7, 7]), "Make a MOBA played from behind the hero in an old city under gas lamps. I play a painted lamplighter. Three lanes, towers, troops and five champions on each side. Make it feel epic.");
        assert_eq!(whole(5, &[0, 0, 1]), "Play it from start to end and tell me where you get stuck. It is an open world and should feel tense, so tell me where it doesn't.");
        for (i, j) in JOBS.iter().enumerate() {
            // The longest words that each dial has.
            let longest: Vec<usize> = j.dials.iter().enumerate().map(|(d, x)| (0..x.all.len()).max_by_key(|n| x.all[*n].words.len() + if d == 0 { x.all[*n].rule.len() } else { 0 }).unwrap()).collect();
            let words = whole(i, &longest);
            assert!(words.len() < 290 && !words.contains(['{', '}']) && !words.contains("  ") && words.ends_with('.'), "{words}");
            assert!((3..=4).contains(&j.dials.len()));
        }
    }
}

//! Every setting of a game with lanes, once: the scripts' usual values, what the editor shows, what AI tools read, and what a change may say.

use serde_json::{Map, Value, json};

/// What a setting can be.
pub enum Takes {
    /// From, to, and the unit.
    Number(f32, f32, &'static str),
    Words,
    Colour,
    Yes,
    /// One of these, with what people read.
    One(&'static [(&'static str, &'static str)]),
    Icon,
    Effect,
}
use Takes::*;

pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub takes: Takes,
    /// What counts while nothing is written down. Null for none.
    usual: &'static str,
    /// For abilities: the kinds that use it. Empty for all.
    pub of: &'static [&'static str],
}
const fn f(name: &'static str, label: &'static str, takes: Takes, usual: &'static str, about: &'static str) -> Field {
    Field { name, label, about, takes, usual, of: &[] }
}
const fn a(name: &'static str, label: &'static str, takes: Takes, usual: &'static str, of: &'static [&'static str], about: &'static str) -> Field {
    Field { name, label, about, takes, usual, of }
}

const TEAM: Takes = One(&[("player", "Yours"), ("enemy", "Theirs")]);

pub const CHAMPION: &[Field] = &[
    f("name", "Name", Words, "\"\"", "Stands over the health bar and in the list at the end"),
    f("team", "Side", TEAM, "\"player\"", "player fights with the person, enemy against them"),
    f("health", "Health", Number(50.0, 5000.0, ""), "560", "At level 1"),
    f("health_level", "Health each level", Number(0.0, 400.0, ""), "38", "More health with each level"),
    f("regen", "Health back", Number(0.0, 60.0, " /s"), "3", "Health that comes back each second"),
    f("speed", "Speed", Number(1.0, 15.0, " m/s"), "6", "For champions of the computer, and for all of them when seen from above, where 4.6 is usual. Otherwise the person's own speed is in the player settings of the scene"),
    f("lane", "Lane", Number(1.0, 4.0, ""), "1", "Where a champion of the computer starts"),
    f("skill", "Skill", Number(0.0, 1.0, ""), "0.5", "How well the computer plays it. 0 is easy, 1 is hard"),
    f("money", "Money at the start", Number(0.0, 20000.0, ""), "0", ""),
    f("color", "Colour", Colour, "null", "For shots and abilities that have none of their own"),
    f("mana", "Mana", Number(0.0, 5000.0, ""), "300", "Only seen from above: what abilities cost is taken from it"),
    f("mana_level", "Mana each level", Number(0.0, 500.0, ""), "45", "Only seen from above"),
    f("role", "Role", One(&[("lane", "Lane"), ("jungle", "Woods")]), "\"lane\"", "Only seen from above: who plays in the woods lives on the creatures there and visits the lanes"),
];
pub const ATTACK: &[Field] = &[
    f("damage", "Damage", Number(0.0, 500.0, ""), "12", "Of each shot"),
    f("rest", "Time between shots", Number(0.04, 4.0, " s"), "0.2", ""),
    f("clip", "Shots until it reloads", Number(1.0, 500.0, ""), "20", ""),
    f("reload", "Time to reload", Number(0.0, 8.0, " s"), "1.7", ""),
    f("range", "Range", Number(2.0, 120.0, " m"), "42", "2 to 4 for somebody who fights with their fists"),
    f("speed", "Speed of the shots", Number(5.0, 200.0, " m/s"), "70", ""),
    f("size", "Size of the shots", Number(0.04, 1.0, " m"), "0.13", ""),
    f("color", "Colour", Colour, "null", ""),
];
/// What an ability can do, with what people read.
pub const DOES: &[(&str, &str, &str)] = &[
    ("bolt", "Bolt", "flies ahead and hurts whoever it hits, or everybody near with a radius"),
    ("blast", "Blast", "strikes a place on the ground after a moment"),
    ("zone", "Zone", "a place on the ground that hurts for some seconds"),
    ("dash", "Dash", "rushes ahead and hurts on the way"),
    ("pull", "Pull", "drags somebody near"),
    ("shield", "Shield", "takes harm for some seconds, for friends nearby too with a radius"),
    ("heal", "Heal", "gives health back, to friends nearby too with a radius"),
];
const KINDS: Takes = One(&[("bolt", "Bolt"), ("blast", "Blast"), ("zone", "Zone"), ("dash", "Dash"), ("pull", "Pull"), ("shield", "Shield"), ("heal", "Heal")]);
const HURTS: &[&str] = &["bolt", "blast", "zone", "dash", "pull"];
const FLIES: &[&str] = &["bolt", "pull"];
const AIMED: &[&str] = &["bolt", "blast", "zone", "dash", "pull"];
pub const ABILITY: &[Field] = &[
    f("name", "Name", Words, "\"\"", ""),
    f("does", "What it does", KINDS, "\"bolt\"", "bolt flies ahead, blast strikes a place, zone hurts there for a while, dash rushes ahead, pull drags somebody near, shield takes harm, heal gives health"),
    f("about", "In words", Words, "\"\"", "What players read about it"),
    f("icon", "Icon", Icon, "\"star\"", "On its button"),
    f("damage", "Strength", Number(0.0, 3000.0, ""), "60", "The harm it does, what a shield takes, or the health it gives"),
    f("cooldown", "Ready again after", Number(0.5, 300.0, " s"), "10", ""),
    f("level", "From level", Number(1.0, 20.0, ""), "1", "The fourth usually needs level 5"),
    f("cost", "Mana", Number(0.0, 1000.0, ""), "null", "Only seen from above. 50 if left out, 100 for the fourth"),
    a("range", "Reaches", Number(1.0, 120.0, " m"), "25", AIMED, ""),
    a("radius", "Radius", Number(0.5, 30.0, " m"), "null", &["bolt", "blast", "zone", "shield", "heal"], "How wide it strikes, or how near friends must be. Without it a bolt hits one, and a shield or heal is for the champion alone"),
    a("speed", "Speed", Number(5.0, 150.0, " m/s"), "36", FLIES, ""),
    a("size", "Size", Number(0.05, 2.0, " m"), "0.34", FLIES, "Of what flies"),
    a("wait", "Strikes after", Number(0.0, 5.0, " s"), "0.5", &["blast", "zone"], "So that one can get away"),
    a("seconds", "Lasts", Number(0.5, 30.0, " s"), "4", &["zone", "shield"], ""),
    a("pull", "Pulls", Number(1.0, 40.0, " m"), "12", &["pull"], "How far"),
    a("stun", "Stuns for", Number(0.0, 6.0, " s"), "0", HURTS, "Nobody can move or fight for so long"),
    a("slow", "Slows by", Number(0.0, 0.95, ""), "0", &["bolt", "blast", "zone", "dash", "pull"], "0.4 takes 40 % of the speed"),
    a("slow_seconds", "Slows for", Number(0.2, 10.0, " s"), "2", HURTS, ""),
    a("effect", "Visual effect", Effect, "null", &["bolt", "blast", "zone", "pull"], "One of list_effects, where it strikes"),
    f("color", "Colour", Colour, "null", "The champion's if left out"),
    f("animation", "Animation", Words, "\"\"", "The name of an animation of the figure. Left out, it throws, points down or lifts its hands as it fits"),
];
pub const MATCH: &[Field] = &[
    f("view", "Seen", One(&[("behind", "From behind"), ("above", "From above")]), "\"behind\"", "above is played with the mouse and needs the scripts above and mind, which the layout classic brings"),
    f("rewards", "Money for", One(&[("shared", "Being near"), ("last_hit", "The last blow")]), "\"shared\"", "last_hit gives money only for the last blow, and experience to everybody near"),
    f("sight", "Sight", Number(0.0, 100.0, " m"), "0", "How far each side sees. 0 for everything"),
    f("wave", "Time between waves", Number(4.0, 300.0, " s"), "28", ""),
    f("first", "First wave after", Number(0.0, 300.0, " s"), "8", ""),
    f("size", "Size of waves", Number(0.0, 6.0, ""), "1", "2 sends twice as many troops, 0 none"),
    f("grows", "Troops grow", Number(0.0, 2.0, ""), "0.1", "How much stronger troops get each minute. 0.1 is a tenth"),
    f("income", "Money each second", Number(0.0, 100.0, ""), "1.6", "For every champion, besides what they earn"),
    f("boldness", "Boldness", Number(0.0, 1.0, ""), "0.35", "How eager champions of the computer are to attack others, seen from above. 0 keeps to the troops, 1 never rests"),
    f("crumble", "Towers crumble after", Number(0.0, 120.0, " min"), "9", "From then on they take a quarter more harm with each minute, so that a match comes to an end"),
    f("limit", "Ends after", Number(1.0, 120.0, " min"), "null", "The better side wins then. Without it the match goes on until a core falls"),
    f("wide", "Troops spread", Number(0.5, 20.0, " m"), "4", "How far to each side of the lane"),
    f("map", "Small map", Yes, "true", "In a corner of the screen"),
    f("display", "Display", Yes, "true", "Time, towers and news at the top. Turn it off for a display of your own"),
];
pub const SIDE: &[Field] = &[f("name", "Name", Words, "\"\"", ""), f("color", "Colour", Colour, "null", "Of its troops' shots, its bars and its marks on the map")];
pub const TROOP: &[Field] = &[
    f("health", "Health", Number(1.0, 20000.0, ""), "", ""),
    f("damage", "Damage", Number(0.0, 1000.0, ""), "", ""),
    f("rest", "Time between blows", Number(0.1, 10.0, " s"), "", ""),
    f("reach", "Reaches", Number(1.0, 40.0, " m"), "", ""),
    f("speed", "Speed", Number(0.5, 15.0, " m/s"), "", ""),
    f("worth", "Worth", Number(0.0, 1000.0, ""), "", "Money for whoever beats it"),
    f("heals", "Heals", Number(0.0, 500.0, ""), "", "Health for a friend nearby, instead of a shot"),
];
/// The three kinds of troops and what they have when nothing else is said, as at the top of `ready/lanes.luau`.
pub const TROOPS: [(&str, &str, [f32; 7]); 3] = [
    ("runner", "Runners", [105.0, 7.0, 1.15, 12.0, 3.7, 24.0, 0.0]),
    ("bruiser", "Bruisers", [260.0, 17.0, 1.3, 2.3, 3.7, 38.0, 0.0]),
    ("mender", "Menders", [85.0, 4.0, 1.6, 11.0, 3.7, 32.0, 14.0]),
];
pub const TOWER: &[Field] = &[
    f("name", "Name", Words, "\"\"", "As in: the lamp of Amber street"),
    f("team", "Side", TEAM, "\"enemy\"", ""),
    f("core", "Heart of the base", Yes, "false", "Its side loses when it falls. It can be hurt when all towers of one lane are down"),
    f("lane", "Lane", Number(1.0, 4.0, ""), "null", "Which lane it guards"),
    f("order", "Falls as number", Number(1.0, 9.0, ""), "1", "1 is the first. Those behind it can't be hurt before"),
    f("health", "Health", Number(10.0, 50000.0, ""), "1350", "2800 for a core if left out"),
    f("damage", "Damage", Number(0.0, 2000.0, ""), "30", ""),
    f("rest", "Time between shots", Number(0.1, 10.0, " s"), "1.1", ""),
    f("range", "Range", Number(2.0, 80.0, " m"), "17", ""),
    f("worth", "Worth", Number(0.0, 5000.0, ""), "110", "Money for every champion of the other side"),
    f("shots_from", "Shoots from", Number(0.0, 60.0, " m"), "null", "Metres above the ground. From its size if left out"),
    f("color", "Colour", Colour, "null", ""),
];
pub const CAMP: &[Field] = &[
    f("name", "Name", Words, "\"\"", ""),
    f("giant", "The great one", Yes, "false", "Whoever beats it makes the troops of their side stronger for a while"),
    f("health", "Health", Number(10.0, 50000.0, ""), "420", "2600 for the great one if left out"),
    f("damage", "Damage", Number(0.0, 2000.0, ""), "20", "42 for the great one if left out"),
    f("rest", "Time between blows", Number(0.3, 10.0, " s"), "1.4", ""),
    f("speed", "Speed", Number(0.0, 15.0, " m/s"), "3.4", ""),
    f("throws", "Hurls stones", Yes, "false", "At whoever is too far away for its fists"),
    f("worth", "Worth", Number(0.0, 5000.0, ""), "70", "Money for whoever beats it. 260 for the great one"),
    f("first", "Comes after", Number(0.0, 1800.0, " s"), "0", ""),
    f("again", "Comes again after", Number(0.0, 1800.0, " s"), "70", "0 for never. 150 for the great one"),
];
pub const BOON: &[Field] = &[
    f("gives", "Gives", One(&[("mixed", "Mixed"), ("haste", "Haste"), ("power", "Power"), ("mending", "Mending")]), "\"mixed\"", "mixed gives another one each time"),
    f("first", "First after", Number(0.0, 1800.0, " s"), "20", ""),
    f("again", "Again after", Number(1.0, 1800.0, " s"), "60", ""),
    f("seconds", "Lasts", Number(1.0, 300.0, " s"), "18", ""),
];
pub const MARKET: &[Field] = &[
    f("title", "Name", Words, "\"\"", ""),
    f("team", "Who may buy here", TEAM, "null", "Both if left out"),
    f("near", "How near", Number(1.0, 30.0, " m"), "5", "Champions can buy from so far"),
];
pub const GOOD: &[Field] = &[
    f("name", "Name", Words, "\"\"", ""),
    f("price", "Price", Number(0.0, 50000.0, ""), "400", ""),
    f("icon", "Icon", Icon, "\"gem\"", ""),
    f("about", "In words", Words, "\"\"", "What players read about it"),
];
pub const GIVES: &[Field] = &[
    f("health", "Health", Number(0.0, 5000.0, ""), "0", "Points"),
    f("regen", "Health back", Number(0.0, 200.0, " /s"), "0", "Points a second"),
    f("damage", "Shots stronger", Number(0.0, 5.0, ""), "0", "0.1 is a tenth"),
    f("power", "Abilities stronger", Number(0.0, 5.0, ""), "0", "0.1 is a tenth"),
    f("haste", "Abilities sooner", Number(0.0, 0.6, ""), "0", "0.1 is a tenth"),
    f("speed", "Faster", Number(0.0, 2.0, ""), "0", "0.1 is a tenth"),
    f("drain", "Heals from shots", Number(0.0, 1.0, ""), "0", "The part of the harm that comes back as health"),
    f("armor", "Less harm", Number(0.0, 0.6, ""), "0", "0.1 is a tenth"),
    f("range", "Shots fly further", Number(0.0, 3.0, ""), "0", "0.1 is a tenth"),
    f("quick", "Strikes faster", Number(0.0, 3.0, ""), "0", "0.1 is a tenth. Only seen from above"),
    f("mana", "Mana", Number(0.0, 5000.0, ""), "0", "Points. Only seen from above"),
    f("flow", "Mana back", Number(0.0, 200.0, " /s"), "0", "Points a second. Only seen from above"),
];

/// The settings of an object with this script.
pub fn of(script: &str) -> Option<&'static [Field]> {
    Some(match script {
        "champion" => CHAMPION,
        "lanes" => MATCH,
        "tower" => TOWER,
        "camp" => CAMP,
        "boon" => BOON,
        "market" => MARKET,
        _ => return None,
    })
}

impl Field {
    /// What counts when it isn't written down. `all` are the settings beside it, as some depend on others.
    pub fn usual(&self, script: &str, all: &impl Fn(&str) -> Option<Value>) -> Value {
        let yes = |k: &str| all(k) == Some(json!(true));
        match (script, self.name) {
            ("tower", "health") if yes("core") => json!(2800),
            ("tower", "worth") if yes("core") => json!(0),
            ("camp", "health") if yes("giant") => json!(2600),
            ("camp", "damage") if yes("giant") => json!(42),
            ("camp", "rest") if yes("giant") => json!(1.8),
            ("camp", "worth") if yes("giant") => json!(260),
            ("camp", "again") if yes("giant") => json!(150),
            ("camp", "throws") => json!(yes("giant")),
            _ => serde_json::from_str(self.usual).unwrap_or(Value::Null),
        }
    }
    /// Whether an ability that does this uses it.
    pub fn fits(&self, does: &str) -> bool {
        self.of.is_empty() || self.of.contains(&does)
    }
    /// Why this value can't stand here.
    fn wrong(&self, v: &Value) -> Option<String> {
        let words = |l: &[(&str, &str)]| l.iter().map(|o| o.0).collect::<Vec<_>>().join(", ");
        match &self.takes {
            _ if v.is_null() => None,
            Number(low, high, _) => (!v.as_f64().is_some_and(|n| (*low as f64..=*high as f64 + 1e-6).contains(&n))).then(|| format!("must be a number from {low} to {high}")),
            Words | Effect => (!v.as_str().is_some_and(|s| s.len() <= 200)).then(|| "must be a short text".into()),
            Colour => serde_json::from_value::<crate::scene::Rgb>(v.clone()).is_err().then(|| "must be a colour such as \"#ffb060\"".into()),
            Yes => (!v.is_boolean()).then(|| "must be true or false".into()),
            One(all) => (!v.as_str().is_some_and(|s| all.iter().any(|o| o.0 == s))).then(|| format!("must be one of: {}", words(all))),
            Icon => (!v.as_str().is_some_and(|s| crate::menu::paint::ICONS_ALL.iter().any(|i| i.0 == s))).then(|| format!("must be one of: {}", crate::menu::paint::icon_names())),
        }
    }
    fn explain(&self) -> String {
        let takes = match &self.takes {
            Number(low, high, unit) => format!("{low} to {high}{unit}"),
            Words => "text".into(),
            Colour => "#rrggbb".into(),
            Yes => "true or false".into(),
            One(all) => all.iter().map(|o| o.0).collect::<Vec<_>>().join(" | "),
            Icon => "an icon".into(),
            Effect => "an effect".into(),
        };
        let usual = match self.usual {
            "null" | "" | "\"\"" => String::new(),
            u => format!(", usually {}", u.trim_matches('"')),
        };
        let of = if self.of.is_empty() { String::new() } else { format!(" [{}]", self.of.join(", ")) };
        format!("  {:<13} {takes}{usual}{of}{}{}", self.name, if self.about.is_empty() { "" } else { ". " }, self.about)
    }
}

/// Check settings before they are taken. `more` are names that stand beside the fields and are looked at elsewhere.
pub fn check(fields: &[Field], given: &Map<String, Value>, whose: &str, more: &[&str]) -> Result<(), String> {
    for (k, v) in given {
        if more.contains(&k.as_str()) {
            continue;
        }
        let Some(field) = fields.iter().find(|f| f.name == k) else {
            return Err(format!("{whose} has no '{k}'. It has: {}", fields.iter().map(|f| f.name).chain(more.iter().copied()).collect::<Vec<_>>().join(", ")));
        };
        if let Some(why) = field.wrong(v) {
            return Err(format!("'{k}' of {whose} {why}"));
        }
    }
    Ok(())
}

/// The abilities that are ready: those of the champions, and more.
pub fn ready() -> Vec<Value> {
    let mut all: Vec<Value> = super::heroes().iter().flat_map(|h| h["abilities"].as_array().cloned().unwrap_or_default()).collect();
    all.extend(serde_json::from_str::<Vec<Value>>(include_str!("abilities.json")).expect("the ready abilities can be read"));
    all
}

/// The ability with this name from those that are ready.
pub fn like(name: &str) -> Result<Value, String> {
    let all = ready();
    let found = all.iter().find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))).cloned();
    found.ok_or_else(|| format!("there is no ready ability '{name}'. There are: {}", all.iter().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", ")))
}

/// Check a whole ability, and fill in the one it is like.
pub fn ability(given: &Value, whose: &str) -> Result<Value, String> {
    let given = match given {
        Value::String(name) => return like(name),
        v => v.as_object().ok_or_else(|| format!("an ability of {whose} must be a set of fields, or the name of a ready one"))?,
    };
    let mut all = match &given.get("like") {
        Some(v) => like(v.as_str().ok_or("'like' must be the name of a ready ability")?)?.as_object().cloned().unwrap_or_default(),
        None => Map::new(),
    };
    check(ABILITY, given, &format!("an ability of {whose}"), &["like"])?;
    for (k, v) in given.iter().filter(|(k, _)| *k != "like") {
        if v.is_null() { all.remove(k) } else { all.insert(k.clone(), v.clone()) };
    }
    if !all.contains_key("name") {
        return Err(format!("an ability of {whose} needs a name"));
    }
    Ok(Value::Object(all))
}

/// Check what stands in the data of a champion.
pub fn champion(given: &Map<String, Value>, more: &[&str]) -> Result<Map<String, Value>, String> {
    let whose = given.get("name").and_then(Value::as_str).unwrap_or("the champion").to_string();
    let beside: Vec<&str> = ["attack", "abilities"].iter().chain(more).copied().collect();
    check(CHAMPION, given, &whose, &beside)?;
    let mut all = given.clone();
    if let Some(v) = given.get("attack").filter(|v| !v.is_null()) {
        check(ATTACK, v.as_object().ok_or("'attack' must be a set of fields")?, &format!("the attack of {whose}"), &[])?;
    }
    if let Some(v) = given.get("abilities").filter(|v| !v.is_null()) {
        let list = v.as_array().filter(|l| l.len() <= 4).ok_or("'abilities' must be a list of up to four")?;
        all.insert("abilities".into(), json!(list.iter().map(|a| ability(a, &whose)).collect::<Result<Vec<_>, _>>()?));
    }
    Ok(all)
}

/// Check the goods of a shop.
pub fn goods(given: &Value) -> Result<(), String> {
    let list = given.as_array().filter(|l| l.len() <= 24).ok_or("'goods' must be a list of up to 24 things")?;
    for g in list {
        let g = g.as_object().ok_or("each of 'goods' must be a set of fields")?;
        let name = g.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or("each of 'goods' needs a name")?;
        check(GOOD, g, name, &["gives"])?;
        if let Some(v) = g.get("gives") {
            check(GIVES, v.as_object().ok_or("'gives' must be a set of fields")?, &format!("'gives' of {name}"), &[])?;
        }
    }
    Ok(())
}

/// What AI tools read before they make a game of this kind.
pub fn guide() -> String {
    let part = |fields: &[Field]| fields.iter().map(Field::explain).collect::<Vec<_>>().join("\n");
    let troops = TROOPS.map(|(name, _, v)| format!("{name} {{health {}, damage {}, rest {}, reach {}, speed {}, worth {}{}}}", v[0], v[1], v[2], v[3], v[4], v[5], if v[6] > 0.0 { format!(", heals {}", v[6]) } else { String::new() })).join(", ");
    format!(
        "{}\nHEROES: \"hero\" {{\"who\": name or id, ..}}. \"attack\" and \"abilities\" stand in there too\n{}\n\nATTACK, in \"attack\" of a hero\n{}\n\nABILITY. In brackets the kinds that use a field\n{}\n  Ready ones for \"like\": {}\n\nRULES: \"rules\" {{..}}, for the whole match. Beside them \"sides\" {{\"player\": {{name, color}}, \"enemy\": {{..}}}} and \"troops\" {{\"runner\": {{..}}, \"bruiser\", \"mender\"}}\n{}\n  Troops: {}\n\nTOWERS: \"towers\" {{\"which\": \"all\" | \"player\" | \"enemy\" | \"core\" | id | a name, ..}}\n{}\n\nCREATURES: \"creatures\" {{\"which\": \"all\" | \"small\" | \"giant\" | id, ..}}\n{}\n\nBOONS: \"boons\" {{\"which\": \"all\" or id, ..}}\n{}\n\nSHOPS: \"shops\" {{\"goods\": [..] for the whole list, \"good\": {{..}} to add or change one, \"remove\": \"a name\", ..}}\n{}\n  Goods:\n{}\n  \"gives\" of a good:\n{}\n",
        include_str!("guide.txt"), part(CHAMPION), part(ATTACK), part(ABILITY), ready().iter().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", "), part(MATCH), troops, part(TOWER), part(CAMP), part(BOON), part(MARKET), part(GOOD), part(GIVES),
    )
}

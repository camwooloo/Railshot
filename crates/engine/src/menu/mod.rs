//! Menus and on-screen displays: title screens, settings, health bars, inventories and everything else in front of a game.
//!
//! A screen is a file in the project's `menus` folder (`menus/NAME.json`): a list of elements in a field that is 1080
//! units high. The same code draws it in the game, in the designer and for AI tools. Games without screens pay nothing,
//! and a display is only painted again when a value on it changes.

pub mod badge;
pub mod desk;
pub mod guide;
pub mod layout;
pub mod paint;
pub mod photo;
pub mod run;
pub mod theme;
pub mod tools;
pub mod values;

use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// The height of a screen in its own units. The width follows from the window, and is at least `WIDE`.
pub const HIGH: f32 = 1080.0;
pub const WIDE: f32 = 1920.0;
const MOST: usize = 1000;

/// What a key, a button of a gamepad or an AI tool can do in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    Next,
    Previous,
    /// Open the pause menu, or close it again.
    Pause,
}

/// The colours that a theme gives, so that one change gives every screen another look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Words.
    Ink,
    /// Words that matter less.
    Muted,
    /// Behind words.
    Panel,
    /// Fields and bars that are empty.
    Field,
    /// Lines around things.
    Line,
    /// What stands out.
    Accent,
    /// Words on that.
    OnAccent,
    Good,
    Bad,
    /// Behind a whole screen.
    Back,
}

impl Role {
    pub const ALL: [(Self, &str); 10] = [
        (Self::Ink, "ink"),
        (Self::Muted, "muted"),
        (Self::Panel, "panel"),
        (Self::Field, "field"),
        (Self::Line, "line"),
        (Self::Accent, "accent"),
        (Self::OnAccent, "on_accent"),
        (Self::Good, "good"),
        (Self::Bad, "bad"),
        (Self::Back, "back"),
    ];
    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// A colour of the theme or one of its own, and how solid it is. Written as "accent", "panel/60" or "#ff8800/50".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub color: Result<Role, Rgb>,
    /// From 0 to 100.
    pub solid: u8,
}

impl Paint {
    pub const fn role(r: Role) -> Self {
        Self {
            color: Ok(r),
            solid: 100,
        }
    }
    pub const fn with(self, solid: u8) -> Self {
        Self { solid, ..self }
    }
    pub fn parse(text: &str) -> Option<Self> {
        let (name, solid) = text
            .trim()
            .split_once('/')
            .map_or((text.trim(), Some(100)), |(a, b)| {
                (a.trim(), b.trim().parse::<u8>().ok().filter(|s| *s <= 100))
            });
        let color = match Role::ALL.iter().find(|r| r.1 == name) {
            Some(r) => Ok(r.0),
            None => Err(Rgb::parse(name)?),
        };
        Some(Self {
            color,
            solid: solid?,
        })
    }
}

impl std::fmt::Display for Paint {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.color {
            Ok(r) => write!(f, "{}", r.name())?,
            Err(c) => write!(f, "{c}")?,
        }
        if self.solid < 100 {
            write!(f, "/{}", self.solid)
        } else {
            Ok(())
        }
    }
}
impl Serialize for Paint {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Paint {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let names: Vec<&str> = Role::ALL.iter().map(|r| r.1).collect();
        Paint::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("'{text}' is not a colour. Use one of {}, or one like #ff8800, each with /60 behind it to let the game show through", names.join(", "))))
    }
}

macro_rules! words {
    ($(#[$about:meta])* $name:ident: $($(#[$note:meta])* $v:ident = $text:literal),+ $(,)?) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$note])* $v),+ }
        impl $name {
            /// All of them with the words for people.
            #[allow(dead_code)]
            pub const ALL: &'static [(Self, &'static str)] = &[$((Self::$v, $text)),+];
        }
    };
}

words!(
    /// What an element is.
    Kind:
    #[default]
    Box = "Panel",
    Text = "Text",
    Picture = "Picture",
    Button = "Button",
    Bar = "Bar",
    Ring = "Ring",
    Slider = "Slider",
    Switch = "Switch",
    Choice = "Choice",
    Input = "Text field",
    Key = "Key",
    Badge = "Badge",
);

words!(
    /// When a badge plays.
    Plays:
    /// As soon as it is there, and again whenever its name or its value changes.
    #[default]
    Shown = "When it appears",
    Change = "When it changes",
    Never = "Never",
);

words!(
    /// The corner or edge that an element keeps its distance to, however wide the window is.
    Anchor:
    #[default]
    TopLeft = "Top left",
    Top = "Top",
    TopRight = "Top right",
    Left = "Left",
    Center = "Centre",
    Right = "Right",
    BottomLeft = "Bottom left",
    Bottom = "Bottom",
    BottomRight = "Bottom right",
);

impl Anchor {
    /// -1 for left or top, 0 for the middle, 1 for right or bottom.
    pub fn sides(self) -> (i8, i8) {
        let i = self as i8;
        (i % 3 - 1, i / 3 - 1)
    }
    pub fn from_sides(x: i8, y: i8) -> Self {
        Self::ALL[((y + 1) * 3 + x + 1) as usize].0
    }
}

words!(
    /// As long as what it lies in, with `x` and `y` left free at both ends.
    Stretch:
    #[default]
    No = "No",
    Width = "Width",
    Height = "Height",
    Both = "Both",
);

words!(
    /// How the elements inside are put in order.
    Flow:
    #[default]
    Free = "Free",
    Column = "Column",
    Row = "Row",
    Grid = "Grid",
);

words!(
    Shape:
    #[default]
    Round = "Round",
    Cut = "Cut corners",
    Slant = "Slanted",
    Arrow = "Pointed",
    Brush = "Brush stroke",
    Oval = "Oval",
);

words!(
    Align:
    Left = "Left",
    #[default]
    Center = "Middle",
    Right = "Right",
);

words!(
    Fit:
    #[default]
    Contain = "Whole",
    Cover = "Fill",
    Stretch = "Stretch",
);

words!(
    /// How a screen comes in.
    Enter:
    None = "At once",
    #[default]
    Fade = "Fade",
    Rise = "Rise",
    Slide = "Slide",
    Grow = "Grow",
);

words!(
    /// What an element does by itself.
    Moves:
    #[default]
    No = "No",
    Pulse = "Pulse",
    Float = "Float",
    Blink = "Blink",
    Shine = "Shine",
);

words!(
    /// How a button looks.
    Style:
    #[default]
    Plain = "Plain",
    Main = "Main",
    Quiet = "Quiet",
    /// Nothing but what is set.
    Bare = "Bare",
);

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
fn yes() -> bool {
    true
}
fn is_yes(v: &bool) -> bool {
    *v
}
fn is_whole(v: &f32) -> bool {
    *v == 1.0
}

/// One thing on a screen. What isn't set comes from the theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Element {
    pub id: String,
    pub kind: Kind,
    /// The element it lies in, or nothing for the screen itself.
    #[serde(rename = "in", skip_serializing_if = "usual")]
    pub parent: String,

    #[serde(skip_serializing_if = "usual")]
    pub at: Anchor,
    #[serde(skip_serializing_if = "usual")]
    pub x: f32,
    #[serde(skip_serializing_if = "usual")]
    pub y: f32,
    #[serde(skip_serializing_if = "usual")]
    pub w: f32,
    #[serde(skip_serializing_if = "usual")]
    pub h: f32,
    #[serde(skip_serializing_if = "usual")]
    pub stretch: Stretch,

    #[serde(skip_serializing_if = "usual")]
    pub flow: Flow,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pad: Option<f32>,
    /// For a grid.
    #[serde(skip_serializing_if = "usual")]
    pub columns: u32,
    /// What doesn't fit can be scrolled to.
    #[serde(skip_serializing_if = "usual")]
    pub scroll: bool,
    /// The name of a list. What lies inside is repeated for each of its entries.
    #[serde(skip_serializing_if = "usual")]
    pub each: String,
    /// Empty places up to this many, for the slots of an inventory.
    #[serde(skip_serializing_if = "usual")]
    pub least: u32,

    #[serde(skip_serializing_if = "usual")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// "title" for that of the theme's titles, one of the engine's, or a file in the project's `fonts` folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// On several lines.
    #[serde(skip_serializing_if = "usual")]
    pub wrap: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Paint>,
    /// A dark edge around the letters, for words in front of the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<f32>,

    #[serde(skip_serializing_if = "usual")]
    pub style: Style,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Paint>,
    /// The fill changes to this one from top to bottom, or as `turn` says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_to: Option<Paint>,
    #[serde(skip_serializing_if = "usual")]
    pub turn: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Paint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<f32>,
    #[serde(skip_serializing_if = "is_whole")]
    pub opacity: f32,

    /// A file in the project's `pictures` folder by its name, or an icon of the engine as "icon:heart".
    #[serde(skip_serializing_if = "usual")]
    pub picture: String,
    #[serde(skip_serializing_if = "usual")]
    pub fit: Fit,

    /// The name of the value that is shown, or changed by the player. "setting:volume" and others are the player's settings.
    #[serde(skip_serializing_if = "usual")]
    pub value: String,
    /// The value of a full bar or slider: a number, or the name of a value.
    #[serde(skip_serializing_if = "usual")]
    pub max: String,
    #[serde(skip_serializing_if = "usual")]
    pub min: f32,
    #[serde(skip_serializing_if = "usual")]
    pub step: f32,
    /// A bar made of so many pieces, such as hearts.
    #[serde(skip_serializing_if = "usual")]
    pub parts: u32,
    #[serde(skip_serializing_if = "usual")]
    pub options: Vec<String>,
    /// The action of the game whose key is shown or changed.
    #[serde(skip_serializing_if = "usual")]
    pub action: String,

    /// What a press does, one after the other.
    #[serde(rename = "do", skip_serializing_if = "usual")]
    pub does: Vec<Do>,
    /// Only there while this is true, such as "has_key", "!has_key" or "health < 30".
    #[serde(rename = "if", skip_serializing_if = "usual")]
    pub only: String,
    /// Grey, and nobody can press it, unless this is true, such as "coins >= price".
    #[serde(skip_serializing_if = "usual")]
    pub needs: String,
    #[serde(skip_serializing_if = "usual")]
    pub moves: Moves,
    /// When a badge plays its timeline.
    #[serde(skip_serializing_if = "usual")]
    pub play: Plays,
    /// The sound of a press, or "none".
    #[serde(skip_serializing_if = "usual")]
    pub sound: String,
    /// Chosen first when the screen opens.
    #[serde(skip_serializing_if = "usual")]
    pub first: bool,
    /// Can't be picked with the mouse in the designer.
    #[serde(skip_serializing_if = "usual")]
    pub locked: bool,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub visible: bool,
}

impl Default for Element {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: Kind::Box,
            parent: String::new(),
            at: Anchor::TopLeft,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            stretch: Stretch::No,
            flow: Flow::Free,
            gap: None,
            pad: None,
            columns: 0,
            scroll: false,
            each: String::new(),
            least: 0,
            text: String::new(),
            size: None,
            weight: None,
            align: None,
            font: None,
            wrap: false,
            color: None,
            outline: None,
            style: Style::Plain,
            fill: None,
            fade_to: None,
            turn: 0.0,
            line: None,
            line_width: None,
            shape: None,
            corner: None,
            shadow: None,
            glow: None,
            opacity: 1.0,
            picture: String::new(),
            fit: Fit::Contain,
            value: String::new(),
            max: String::new(),
            min: 0.0,
            step: 0.0,
            parts: 0,
            options: vec![],
            action: String::new(),
            does: vec![],
            only: String::new(),
            needs: String::new(),
            moves: Moves::No,
            play: Plays::Shown,
            sound: String::new(),
            first: false,
            locked: false,
            visible: true,
        }
    }
}

impl Element {
    /// The player can choose it.
    pub fn pressable(&self) -> bool {
        matches!(
            self.kind,
            Kind::Button | Kind::Slider | Kind::Switch | Kind::Choice | Kind::Input
        ) || self.kind == Kind::Key && !self.does.is_empty()
    }
    /// What it is called where a list shows it.
    pub fn title(&self) -> String {
        let words: String = self.text.chars().take(24).collect();
        if words.trim().is_empty() {
            crate::editor::widgets::spoken(&self.id)
        } else {
            words.replace('\n', " ")
        }
    }
}

/// What a press does, written as a word and what it is about: "open settings".
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Another screen in front of this one. Going back leads here.
    Open(String),
    /// Back to the screen before, or to the game.
    Back,
    /// All menus away, back to the game.
    Close,
    /// Start the scene again.
    Restart,
    Quit,
    Scene(String),
    /// A message for scripts.
    Send(String),
    Show(String),
    Hide(String),
    Set(String, Value),
    Add(String, f64),
    Flip(String),
    /// Keep or bring back the game under this name.
    Save(String),
    Load(String),
    /// Wait for a new key for this action.
    Bind(String),
    /// The player's settings or keys as they were at first.
    Reset(String),
}

impl Do {
    /// Every action with the word for it and what people read.
    pub const ALL: [(&'static str, &'static str, &'static str); 16] = [
        ("open", "Open a menu", "its name"),
        ("back", "Go back", ""),
        ("close", "Close, back to the game", ""),
        ("restart", "Start the scene again", ""),
        ("quit", "Leave the game", ""),
        ("scene", "Go to a scene", "its name"),
        ("send", "Tell the scripts", "a message, heard with on()"),
        ("show", "Show a display", "its name"),
        ("hide", "Hide a screen", "its name"),
        ("set", "Set a value", "its name and the value"),
        ("add", "Add to a value", "its name and a number"),
        ("flip", "Turn a value on or off", "its name"),
        ("save", "Save the game", "the name of the place"),
        ("load", "Load a saved game", "the name of the place"),
        ("bind", "Change a key", "the action"),
        ("reset", "Reset", "settings or keys"),
    ];

    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (word, rest) = text
            .split_once(char::is_whitespace)
            .map_or((text, ""), |(a, b)| (a, b.trim()));
        let name = || {
            if rest.is_empty() {
                Err(format!(
                    "'{word}' needs a name behind it, such as '{word} something'"
                ))
            } else {
                Ok(rest.to_string())
            }
        };
        let two = || {
            rest.split_once(char::is_whitespace)
                .map(|(a, b)| (a.to_string(), b.trim()))
                .ok_or(format!(
                    "'{word}' needs a name and a value, such as '{word} coins 5'"
                ))
        };
        let none = |d: Self| {
            if rest.is_empty() {
                Ok(d)
            } else {
                Err(format!("'{word}' stands alone, without '{rest}'"))
            }
        };
        // Names may come from an entry of a list, which is only known later.
        let file = || {
            name().and_then(|n| {
                if n.contains('{') {
                    Ok(n)
                } else {
                    crate::assets::plain_name(&n).map(String::from)
                }
            })
        };
        match word {
            "open" => Ok(Self::Open(file()?)),
            "back" => none(Self::Back),
            "close" => none(Self::Close),
            "restart" => none(Self::Restart),
            "quit" => none(Self::Quit),
            "scene" => Ok(Self::Scene(file()?)),
            "send" => Ok(Self::Send(name()?)),
            "show" => Ok(Self::Show(file()?)),
            "hide" => Ok(Self::Hide(file()?)),
            "set" => two()
                .map(|(n, v)| Self::Set(n, serde_json::from_str(v).unwrap_or_else(|_| json!(v)))),
            "add" => two().and_then(|(n, v)| {
                Ok(Self::Add(
                    n,
                    v.parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or(format!("'{v}' is not a number"))?,
                ))
            }),
            "flip" => Ok(Self::Flip(name()?)),
            "save" => Ok(Self::Save(file()?)),
            "load" => Ok(Self::Load(file()?)),
            "bind" => Ok(Self::Bind(name()?)),
            "reset" if matches!(rest, "settings" | "keys") => Ok(Self::Reset(rest.into())),
            "reset" => Err("'reset' needs 'settings' or 'keys' behind it".into()),
            _ => Err(format!(
                "'{word}' is nothing that a button can do. There are: {}",
                Self::ALL.map(|a| a.0).join(", ")
            )),
        }
    }
    pub fn word(&self) -> &'static str {
        let i = match self {
            Self::Open(_) => 0,
            Self::Back => 1,
            Self::Close => 2,
            Self::Restart => 3,
            Self::Quit => 4,
            Self::Scene(_) => 5,
            Self::Send(_) => 6,
            Self::Show(_) => 7,
            Self::Hide(_) => 8,
            Self::Set(..) => 9,
            Self::Add(..) => 10,
            Self::Flip(_) => 11,
            Self::Save(_) => 12,
            Self::Load(_) => 13,
            Self::Bind(_) => 14,
            Self::Reset(_) => 15,
        };
        Self::ALL[i].0
    }
    /// What stands behind the word.
    pub fn about(&self) -> String {
        match self {
            Self::Back | Self::Close | Self::Restart | Self::Quit => String::new(),
            Self::Open(n)
            | Self::Scene(n)
            | Self::Send(n)
            | Self::Show(n)
            | Self::Hide(n)
            | Self::Flip(n)
            | Self::Save(n)
            | Self::Load(n)
            | Self::Bind(n)
            | Self::Reset(n) => n.clone(),
            Self::Set(n, Value::String(s)) if serde_json::from_str::<Value>(s).is_err() => {
                format!("{n} {s}")
            }
            Self::Set(n, v) => format!("{n} {v}"),
            Self::Add(n, v) => format!("{n} {v}"),
        }
    }
}
impl std::fmt::Display for Do {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{}",
            format!("{} {}", self.word(), self.about()).trim_end()
        )
    }
}
impl Serialize for Do {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Do {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Do::parse(&String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// A whole menu or display.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Screen {
    /// What it is for, in a few words.
    #[serde(skip_serializing_if = "usual")]
    pub about: String,
    /// True for a menu, which takes the mouse, keys and gamepad while it is open. False for a display over the game.
    pub menu: bool,
    /// The game stands still meanwhile.
    pub pauses: bool,
    /// Nothing below it is shown, such as the health bar.
    #[serde(skip_serializing_if = "usual")]
    pub alone: bool,
    /// The name of a theme, or nothing for that of the scene.
    #[serde(skip_serializing_if = "usual")]
    pub theme: String,
    /// Colours in place of those of the theme, such as "accent": "#ff4060".
    #[serde(skip_serializing_if = "usual")]
    pub colors: BTreeMap<String, Rgb>,
    /// A colour over the game behind it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<Paint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind_to: Option<Paint>,
    /// A picture behind everything.
    #[serde(skip_serializing_if = "usual")]
    pub picture: String,
    pub enter: Enter,
    /// How long that takes.
    pub seconds: f32,
    /// What Escape and B do: "back" if left out. An empty list for menus that must be answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Vec<Do>>,
    /// Values to begin with. What a script has set already stays.
    #[serde(skip_serializing_if = "usual")]
    pub values: Map<String, Value>,
    /// Values for pictures and the designer alone. A game never sees them.
    #[serde(skip_serializing_if = "usual")]
    pub examples: Map<String, Value>,
    /// From the back to the front.
    pub elements: Vec<Element>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            about: String::new(),
            menu: false,
            pauses: false,
            alone: false,
            theme: String::new(),
            colors: BTreeMap::new(),
            behind: None,
            behind_to: None,
            picture: String::new(),
            enter: Enter::Fade,
            seconds: 0.25,
            back: None,
            values: Map::new(),
            examples: Map::new(),
            elements: vec![],
        }
    }
}

impl Screen {
    /// The values that it is shown with outside of a game.
    pub fn example_values(&self) -> values::Values {
        self.values
            .iter()
            .chain(&self.examples)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
    pub fn get(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn at(&self, id: &str) -> Option<usize> {
        self.elements.iter().position(|e| e.id == id)
    }
    /// A name for a new element that isn't taken.
    pub fn free_id(&self, like: &str) -> String {
        let base = like
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end_matches('-');
        let base = if base.is_empty() { "element" } else { base };
        std::iter::once(base.to_string())
            .chain((2..).map(|i| format!("{base}-{i}")))
            .find(|n| self.get(n).is_none())
            .unwrap_or_default()
    }
    /// Whether `id` lies somewhere in `parent`.
    pub fn lies_in(&self, id: &str, parent: &str) -> bool {
        let mut now = id;
        // Never longer than there are elements, whatever the file says.
        for _ in 0..=self.elements.len() {
            match self.get(now) {
                Some(e) if e.parent == parent => return true,
                Some(e) if !e.parent.is_empty() => now = &e.parent,
                _ => return false,
            }
        }
        true
    }
    /// An element and everything in it.
    pub fn with_all(&self, id: &str) -> Vec<&Element> {
        self.elements
            .iter()
            .filter(|e| e.id == id || self.lies_in(&e.id, id))
            .collect()
    }
    pub fn remove(&mut self, id: &str) {
        let all: Vec<String> = self.with_all(id).iter().map(|e| e.id.clone()).collect();
        self.elements.retain(|e| !all.contains(&e.id));
    }

    pub fn check(&self) -> Result<(), String> {
        if self.elements.len() > MOST {
            return Err(format!("a screen can have {MOST} elements at most"));
        }
        if !self.theme.is_empty() && theme::find(&self.theme).is_none() {
            return Err(format!(
                "there is no theme '{}'. There are: {}",
                self.theme,
                theme::names()
            ));
        }
        if let Some(c) = self
            .colors
            .keys()
            .find(|k| !Role::ALL.iter().any(|r| r.1 == *k))
        {
            return Err(format!(
                "'{c}' is no colour of a theme. There are: {}",
                Role::ALL.map(|r| r.1).join(", ")
            ));
        }
        if !(0.0..=5.0).contains(&self.seconds) {
            return Err("'seconds' must be from 0 to 5".into());
        }
        let mut seen = std::collections::HashSet::new();
        for e in &self.elements {
            if e.id.is_empty() || e.id.len() > 64 || e.id.contains(['#', '/']) {
                return Err(format!(
                    "'{}' can't be the id of an element. Every one needs an id of up to 64 letters, without # and /",
                    e.id
                ));
            }
            if !seen.insert(&e.id) {
                return Err(format!("two elements have the id '{}'", e.id));
            }
        }
        for e in &self.elements {
            let bad = |why: String| Err(format!("'{}': {why}", e.id));
            if !e.parent.is_empty() {
                if self.get(&e.parent).is_none() {
                    return bad(format!(
                        "there is no element '{}' for it to lie in",
                        e.parent
                    ));
                }
                if self.lies_in(&e.parent, &e.id) || e.parent == e.id {
                    return bad("it can't lie in itself".into());
                }
            }
            let some = [
                e.gap,
                e.pad,
                e.size,
                e.weight,
                e.outline,
                e.line_width,
                e.corner,
                e.shadow,
                e.glow,
            ];
            let numbers = [e.x, e.y, e.w, e.h, e.turn, e.opacity, e.min, e.step];
            if some
                .into_iter()
                .flatten()
                .chain(numbers)
                .any(|v| !v.is_finite() || v.abs() > 1.0e6)
            {
                return bad("it has a number that is out of range".into());
            }
            if e.w < 0.0
                || e.h < 0.0
                || some.into_iter().flatten().any(|v| v < 0.0)
                || !(0.0..=1.0).contains(&e.opacity)
            {
                return bad("sizes can't be below 0, and opacity goes from 0 to 1".into());
            }
            if e.size.is_some_and(|s| !(4.0..=600.0).contains(&s)) {
                return bad("the size of letters goes from 4 to 600".into());
            }
            if e.columns > 64 || e.least > 500 || e.parts > 200 {
                return bad("there are too many columns, places or parts".into());
            }
            if let Some(i) = e.picture.strip_prefix("icon:").filter(|i| !i.contains('{'))
                && paint::icon(i).is_none()
            {
                return bad(format!(
                    "there is no icon '{i}'. There are: {}",
                    paint::icon_names()
                ));
            }
            values::check_condition(&e.only)
                .and_then(|()| values::check_condition(&e.needs))
                .or_else(bad)?;
        }
        Ok(())
    }
}

pub struct Ready {
    pub name: &'static str,
    source: &'static str,
}

macro_rules! ready {
    ($($name:literal),* $(,)?) => { &[$(Ready { name: $name, source: include_str!(concat!("ready/", $name, ".json")) }),*] };
}

/// Screens that come with the engine. One of the project's own with the same name takes the place of one.
pub const READY: &[Ready] = ready!(
    "title",
    "pause",
    "settings",
    "hud-adventure",
    "hud-action",
    "hud-rules",
    "hud-gun",
    "hud-talk",
    "inventory",
    "dialogue",
    "shop",
    "saves",
    "controls",
    "game-over",
    "you-win",
    "credits",
    "rank-up",
    "ranks",
    "knock-out",
    "voice-line"
);

impl Ready {
    pub fn screen(&self) -> Result<Screen, String> {
        serde_json::from_str(self.source).map_err(|e| format!("{}: {e}", self.name))
    }
}

/// A screen from text or from what an AI tool sends.
pub fn read(v: &Value) -> Result<Screen, String> {
    let s: Screen =
        serde_json::from_value(v.clone()).map_err(|e| format!("the screen can't be read: {e}"))?;
    s.check()?;
    Ok(s)
}

/// The project's own screens.
pub fn own(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path());
    let mut all: Vec<String> = files
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .collect();
    all.sort();
    all
}

/// Every screen that a game in this project can show.
pub fn names(folder: &Path) -> Vec<String> {
    let mut all = own(folder);
    all.extend(
        READY
            .iter()
            .map(|r| r.name.to_string())
            .filter(|n| !all.contains(n))
            .collect::<Vec<_>>(),
    );
    all.sort();
    all
}

pub fn load(folder: &Path, name: &str) -> Result<Screen, String> {
    let file = folder.join(format!("{}.json", crate::assets::plain_name(name)?));
    match (
        std::fs::read_to_string(&file),
        READY.iter().find(|r| r.name == name),
    ) {
        (Ok(text), _) => {
            let s: Screen =
                serde_json::from_str(&text).map_err(|e| format!("menus/{name}.json: {e}"))?;
            s.check().map_err(|e| format!("menus/{name}.json: {e}"))?;
            Ok(s)
        }
        (_, Some(r)) => r.screen(),
        _ => Err(format!(
            "there is no menu '{name}'. There are: {}",
            names(folder).join(", ")
        )),
    }
}

pub fn save(folder: &Path, name: &str, s: &Screen) -> Result<(), String> {
    s.check()?;
    write(folder, name, json!(s))
}

pub(crate) fn write(folder: &Path, name: &str, v: Value) -> Result<(), String> {
    let path = folder.join(format!("{}.json", crate::assets::plain_name(name)?));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let text = serde_json::to_string_pretty(&tidy(v)).map_err(|e| e.to_string())?;
    std::fs::write(&temp, text)
        .and_then(|_| std::fs::rename(&temp, &path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Numbers as people write them, without the noise of short floats.
pub fn tidy(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64().filter(|_| !n.is_i64() && !n.is_u64()) {
            Some(f) if f.fract() == 0.0 && f.abs() < 1.0e9 => json!(f as i64),
            Some(f) => json!((f * 1000.0).round() / 1000.0),
            None => Value::Number(n),
        },
        Value::Array(a) => a.into_iter().map(tidy).collect(),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, tidy(v))).collect()),
        v => v,
    }
}

/// Change a screen by a list of steps, as AI tools do. Nothing is changed if one of them fails.
pub fn change(old: &Screen, ops: &Value) -> Result<Screen, String> {
    let ops = ops.as_array().ok_or("'changes' must be a list")?;
    let mut s = old.clone();
    for (i, op) in ops.iter().enumerate() {
        step(&mut s, op).map_err(|e| format!("change {}: {e}", i + 1))?;
    }
    s.check()?;
    Ok(s)
}

pub(crate) fn patch<T: Serialize + serde::de::DeserializeOwned>(
    old: &T,
    with: &Value,
    what: &str,
) -> Result<T, String> {
    let (Value::Object(mut all), Some(new)) = (json!(old), with.as_object()) else {
        return Err(format!("'{what}' must be a set of fields"));
    };
    for (k, v) in new {
        // Nothing means what the theme says.
        if v.is_null() {
            all.remove(k)
        } else {
            all.insert(k.clone(), v.clone())
        };
    }
    serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())
}

fn step(s: &mut Screen, op: &Value) -> Result<(), String> {
    let id = || op["id"].as_str().ok_or("'id' is needed".to_string());
    let find = |s: &Screen, id: &str| {
        s.at(id).ok_or_else(|| {
            format!(
                "there is no element '{id}'. There are: {}",
                s.elements
                    .iter()
                    .map(|e| e.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
    };
    match op["op"].as_str().unwrap_or("") {
        "screen" => {
            if op["set"].get("elements").is_some() {
                return Err("elements are changed with add, update and delete".into());
            }
            *s = patch(s, &op["set"], "set")?;
        }
        "add" => {
            let mut e: Element = patch(&Element::default(), &op["element"], "element")?;
            if e.id.is_empty() {
                let like = serde_json::to_value(e.kind)
                    .ok()
                    .and_then(|k| k.as_str().map(String::from))
                    .unwrap_or_default();
                e.id = s.free_id(&like);
            } else if s.get(&e.id).is_some() {
                return Err(format!("there is an element '{}' already", e.id));
            }
            let place = match op["before"].as_str() {
                Some(b) => find(s, b)?,
                None => s.elements.len(),
            };
            s.elements.insert(place, e);
        }
        "update" => {
            let old = id()?.to_string();
            let i = find(s, &old)?;
            let new: Element = patch(&s.elements[i], &op["set"], "set")?;
            let renamed = new.id.clone();
            s.elements[i] = new;
            s.elements
                .iter_mut()
                .filter(|e| e.parent == old)
                .for_each(|e| e.parent = renamed.clone());
        }
        "delete" => {
            let id = id()?;
            find(s, id)?;
            s.remove(id);
        }
        "move" => {
            let i = find(s, id()?)?;
            let e = s.elements.remove(i);
            let place = match op["before"].as_str() {
                Some(b) => find(s, b)?,
                None => s.elements.len(),
            };
            s.elements.insert(place, e);
        }
        other => {
            return Err(format!(
                "unknown op '{other}'. Use screen, add, update, delete or move"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_ready_can_be_read_and_leads_somewhere() {
        let none = Path::new("no-menus");
        for r in READY {
            let s = r.screen().unwrap();
            s.check().unwrap_or_else(|e| panic!("{}: {e}", r.name));
            assert!(s.about.len() > 10, "{}", r.name);
            for d in s.elements.iter().flat_map(|e| &e.does) {
                if let Do::Open(n) | Do::Show(n) = d {
                    load(none, n).unwrap();
                }
            }
            // What is written is read the same.
            let again = read(&serde_json::from_str(&tidy(json!(s)).to_string()).unwrap()).unwrap();
            assert_eq!(again, s, "{}", r.name);
        }
    }

    #[test]
    fn actions_are_written_as_they_are_read() {
        for t in [
            "open settings",
            "back",
            "send buy",
            "set lives 3",
            "set mode hard",
            "add coins -5",
            "flip map",
            "scene level-2",
            "load {slot}",
            "reset keys",
        ] {
            assert_eq!(Do::parse(t).unwrap().to_string(), t);
        }
        for t in [
            "open",
            "open ../x",
            "fly",
            "back home",
            "add coins much",
            "reset",
            "set x",
        ] {
            assert!(Do::parse(t).is_err(), "{t}");
        }
        assert_eq!(
            Do::parse("set name \"7\"").unwrap(),
            Do::Set("name".into(), json!("7"))
        );
    }

    #[test]
    fn changes_are_all_or_nothing() {
        let s = change(&Screen::default(), &json!([
            { "op": "screen", "set": { "menu": true, "theme": "neon" } },
            { "op": "add", "element": { "id": "list", "kind": "box", "flow": "column" } },
            { "op": "add", "element": { "kind": "button", "in": "list", "text": "Play", "do": ["close"] } },
            { "op": "add", "element": { "kind": "button", "in": "list", "text": "Quit", "fill": "accent/40" }, "before": "button" },
        ])).unwrap();
        assert_eq!(
            s.elements.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["list", "button-2", "button"]
        );
        let t = change(&s, &json!([{ "op": "update", "id": "list", "set": { "id": "all" } }, { "op": "update", "id": "button-2", "set": { "fill": null } }])).unwrap();
        assert!(
            t.get("button").unwrap().parent == "all" && t.get("button-2").unwrap().fill.is_none()
        );
        assert!(
            change(&t, &json!([{ "op": "delete", "id": "all" }]))
                .unwrap()
                .elements
                .is_empty()
        );
        for (bad, why) in [
            (
                json!([{ "op": "add", "element": { "id": "x", "in": "nowhere" } }]),
                "nowhere",
            ),
            (
                json!([{ "op": "update", "id": "list", "set": { "in": "list" } }]),
                "itself",
            ),
            (
                json!([{ "op": "add", "element": { "colour": "red" } }]),
                "unknown field",
            ),
            (
                json!([{ "op": "add", "element": { "color": "red" } }]),
                "not a colour",
            ),
            (
                json!([{ "op": "add", "element": { "picture": "icon:nope" } }]),
                "no icon",
            ),
            (
                json!([{ "op": "screen", "set": { "theme": "nope" } }]),
                "no theme",
            ),
        ] {
            let e = change(&s, &bad).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }
}

//! Crosshair: every game option, the import code and where each stroke goes. Independent of window and video.
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct CrosshairLines {
    pub shows: bool,
    pub thickness: f32,
    pub length: f32,
    pub vertical: f32,
    /// Own vertical length.
    pub separate: bool,
    pub offset: f32,
    pub opacity: f32,
    /// Error that spreads the lines, and how much of it shows.
    pub movement: bool,
    pub shot: bool,
    pub movement_scale: f32,
    pub firing_scale: f32,
}

impl Default for CrosshairLines {
    fn default() -> Self {
        Self {
            shows: true,
            thickness: 2.0,
            length: 6.0,
            vertical: 6.0,
            separate: false,
            offset: 3.0,
            opacity: 0.8,
            movement: false,
            shot: true,
            movement_scale: 1.0,
            firing_scale: 1.0,
        }
    }
}

/// 0xRRGGBB
pub const COLORS: [u32; 8] = [
    0xFFFFFF, 0x00FF00, 0x7FFF00, 0xDFFF00, 0xFFFF00, 0x00FFFF, 0xFF00FF, 0xFF0000,
];

fn color_of(color: i32, own: bool, rgba: u32) -> u32 {
    if own || color > 7 {
        rgba >> 8
    } else {
        COLORS[color.max(0) as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrosshairLayer {
    /// 0 to 7: game colors; 8: custom.
    pub color: i32,
    pub rgba: u32,
    pub custom_color: bool,
    pub outline: bool,
    pub outline_thickness: f32,
    pub outline_opacity: f32,
    pub point: bool,
    pub dot_thickness: f32,
    pub dot_opacity: f32,
    /// "Override Firing Error Offset With Crosshair Offset"
    pub no_min_error: bool,
    pub inside: CrosshairLines,
    pub outside: CrosshairLines,
}

impl Default for CrosshairLayer {
    fn default() -> Self {
        Self {
            color: 0,
            rgba: 0xFFFF_FFFF,
            custom_color: false,
            outline: true,
            outline_thickness: 1.0,
            outline_opacity: 0.5,
            point: false,
            dot_thickness: 2.0,
            dot_opacity: 1.0,
            no_min_error: false,
            inside: CrosshairLines::default(),
            outside: CrosshairLines {
                length: 2.0,
                vertical: 2.0,
                offset: 10.0,
                opacity: 0.35,
                movement: true,
                ..Default::default()
            },
        }
    }
}

impl CrosshairLayer {
    /// 0xRRGGBB
    pub fn final_color(&self) -> u32 {
        color_of(self.color, self.custom_color, self.rgba)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScopeCrosshair {
    pub color: i32,
    pub rgba: u32,
    pub custom_color: bool,
    pub point: bool,
    pub size: f32,
    pub opacity: f32,
}

impl Default for ScopeCrosshair {
    fn default() -> Self {
        Self {
            color: 7,
            rgba: 0xFFFF_FFFF,
            custom_color: false,
            point: true,
            size: 1.0,
            opacity: 0.75,
        }
    }
}

impl ScopeCrosshair {
    pub fn final_color(&self) -> u32 {
        color_of(self.color, self.custom_color, self.rgba)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crosshair {
    pub name: String,
    pub advanced: bool,
    pub primary_when_aiming: bool,
    pub primary_for_all: bool,
    pub fade_on_shot: bool,
    pub spectated: bool,
    pub primary: CrosshairLayer,
    pub sight: CrosshairLayer,
    pub scope: ScopeCrosshair,
    /// Keys we do not know: the section, the key and the value, returned on export.
    pub others: Vec<(char, String, String)>,
}

impl Default for Crosshair {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            advanced: false,
            primary_when_aiming: true,
            primary_for_all: false,
            fade_on_shot: true,
            spectated: true,
            primary: CrosshairLayer::default(),
            sight: CrosshairLayer::default(),
            scope: ScopeCrosshair::default(),
            others: Vec::new(),
        }
    }
}

enum Value<'a> {
    Bool(&'a mut bool),
    /// Up to this one.
    Int(&'a mut i32, i32),
    /// From, to, and only whole ones.
    Num(&'a mut f32, f32, f32, bool),
    Color(&'a mut u32),
}

impl Value<'_> {
    /// False: the text does not suit it, and it stays as it was.
    fn read(&mut self, text: &str) -> bool {
        if let Value::Color(c) = self {
            let suits = text.len() == 8 && text.bytes().all(|q| q.is_ascii_hexdigit());
            if let (true, Ok(v)) = (suits, u32::from_str_radix(text, 16)) {
                **c = v;
            }
            return suits;
        }
        let Some(f) = text.parse().ok().filter(|f: &f32| f.is_finite()) else {
            return false;
        };
        match self {
            Value::Bool(b) if f == 0.0 || f == 1.0 => **b = f != 0.0,
            Value::Int(i, hi) if f >= 0.0 && f <= *hi as f32 && f == f.floor() => **i = f as i32,
            Value::Num(x, lo, hi, whole) if f >= *lo && f <= *hi && (!*whole || f == f.floor()) => {
                **x = f;
            }
            _ => return false,
        }
        true
    }

    fn write(&self) -> String {
        match self {
            Value::Bool(b) => (**b as i32).to_string(),
            Value::Int(i, _) => i.to_string(),
            Value::Num(f, ..) => format!("{f:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .into(),
            Value::Color(c) => format!("{c:08X}"),
        }
    }
}

type Fields<'a> = Vec<(&'static str, Value<'a>)>;

/// The keys of some lines, in the order of `add_lines`: of the inner ones and of the outer ones.
const INSIDE: [&str; 11] = [
    "0b", "0t", "0l", "0v", "0g", "0o", "0a", "0m", "0f", "0s", "0e",
];
const OUTSIDE: [&str; 11] = [
    "1b", "1t", "1l", "1v", "1g", "1o", "1a", "1m", "1f", "1s", "1e",
];

fn add_lines<'a>(
    v: &mut Fields<'a>,
    k: [&'static str; 11],
    l: &'a mut CrosshairLines,
    max_length: f32,
    max_offset: f32,
) {
    use Value::*;
    v.extend([
        (k[0], Bool(&mut l.shows)),
        (k[1], Num(&mut l.thickness, 0.0, 10.0, true)),
        (k[2], Num(&mut l.length, 0.0, max_length, true)),
        (k[3], Num(&mut l.vertical, 0.0, 20.0, true)),
        (k[4], Bool(&mut l.separate)),
        (k[5], Num(&mut l.offset, 0.0, max_offset, true)),
        (k[6], Num(&mut l.opacity, 0.0, 1.0, false)),
        (k[7], Bool(&mut l.movement)),
        (k[8], Bool(&mut l.shot)),
        (k[9], Num(&mut l.movement_scale, 0.0, 3.0, false)),
        (k[10], Num(&mut l.firing_scale, 0.0, 3.0, false)),
    ]);
}

fn add_layer<'a>(
    v: &mut Fields<'a>,
    m: &'a mut CrosshairLayer,
    general: Option<(&'a mut bool, &'a mut bool)>,
) {
    use Value::*;
    v.extend([
        ("c", Int(&mut m.color, 8)),
        ("u", Color(&mut m.rgba)),
        ("h", Bool(&mut m.outline)),
        ("t", Num(&mut m.outline_thickness, 1.0, 6.0, true)),
        ("o", Num(&mut m.outline_opacity, 0.0, 1.0, false)),
        ("d", Bool(&mut m.point)),
        ("b", Bool(&mut m.custom_color)),
        ("z", Num(&mut m.dot_thickness, 1.0, 6.0, true)),
        ("a", Num(&mut m.dot_opacity, 0.0, 1.0, false)),
    ]);
    if let Some((fade_on_shot, spectated)) = general {
        v.extend([("f", Bool(fade_on_shot)), ("s", Bool(spectated))]);
    }
    v.push(("m", Bool(&mut m.no_min_error)));
    add_lines(v, INSIDE, &mut m.inside, 20.0, 20.0);
    add_lines(v, OUTSIDE, &mut m.outside, 10.0, 40.0);
}

/// Every key of one section, in the order the game exports. The same list is used for reading and writing.
fn section(s: char, c: &mut Crosshair) -> Fields<'_> {
    use Value::*;
    let mut v = Vec::new();
    match s {
        '0' => v.extend([
            ("p", Bool(&mut c.primary_when_aiming)),
            ("c", Bool(&mut c.primary_for_all)),
            ("s", Bool(&mut c.advanced)),
        ]),
        'P' => add_layer(
            &mut v,
            &mut c.primary,
            Some((&mut c.fade_on_shot, &mut c.spectated)),
        ),
        'A' => add_layer(&mut v, &mut c.sight, None),
        _ => v.extend([
            ("b", Bool(&mut c.scope.custom_color)),
            ("c", Int(&mut c.scope.color, 8)),
            ("t", Color(&mut c.scope.rgba)),
            ("d", Bool(&mut c.scope.point)),
            ("s", Num(&mut c.scope.size, 0.0, 4.0, false)),
            ("o", Num(&mut c.scope.opacity, 0.0, 1.0, false)),
        ]),
    }
    v
}

impl Crosshair {
    pub fn layer_for(&self, aiming: bool) -> &CrosshairLayer {
        if aiming && !self.primary_when_aiming {
            &self.sight
        } else {
            &self.primary
        }
    }

    /// From a code of the game, with this name. An error says what is wrong with it.
    pub fn read(code: &str, name: &str) -> Result<Crosshair, String> {
        let code: String = code
            .chars()
            .filter(|c| !c.is_ascii_whitespace() && *c != '\x0b')
            .collect();
        let mut p: Vec<&str> = code.split(';').collect();
        if p.len() > 1 && p[p.len() - 1].is_empty() {
            p.pop();
        }
        if p[0] != "0" {
            return Err("The code must start with 0".into());
        }
        let mut n = Crosshair {
            name: name.into(),
            ..Default::default()
        };
        let mut s = '0';
        let mut views = HashSet::new();
        let mut loaded: HashSet<(char, &str)> = HashSet::new();
        let mut i = 1;
        while i < p.len() {
            if let "P" | "A" | "S" = p[i] {
                if !views.insert(p[i]) {
                    return Err(format!("Section {} appears twice", p[i]));
                }
                s = p[i].chars().next().unwrap_or('0');
                i += 1;
                continue;
            }
            let (key, Some(&value)) = (p[i], p.get(i + 1)) else {
                return Err(format!("Incomplete code near \"{}\"", p[i]));
            };
            if key.is_empty() {
                return Err("Incomplete code near \"\"".into());
            }
            let known = section(s, &mut n).into_iter().find(|(k, _)| *k == key);
            match known.map(|(_, mut v)| v.read(value)) {
                None => n.others.push((s, key.into(), value.into())),
                Some(false) => return Err(format!("Invalid value: {key};{value}")),
                Some(true) => {}
            }
            loaded.insert((s, key));
            i += 2;
        }
        // Without its own vertical length, it follows the horizontal one.
        for (l, k) in [
            (&mut n.primary.inside, ('P', "0v")),
            (&mut n.primary.outside, ('P', "1v")),
            (&mut n.sight.inside, ('A', "0v")),
            (&mut n.sight.outside, ('A', "1v")),
        ] {
            if !l.separate && !loaded.contains(&k) {
                l.vertical = l.length;
            }
        }
        Ok(n)
    }

    /// Only what differs from the default, as the game exports.
    pub fn write(&self) -> String {
        let (mut player, mut standard) = (self.clone(), Crosshair::default());
        for m in [&mut player.primary, &mut player.sight] {
            for l in [&mut m.inside, &mut m.outside] {
                if !l.separate {
                    l.vertical = l.length;
                }
            }
        }
        let mut r = String::from("0");
        for s in ['0', 'P', 'A', 'S'] {
            let a: Vec<_> = section(s, &mut player)
                .iter()
                .map(|(k, v)| (*k, v.write()))
                .collect();
            let separate = |key: &str| a.iter().any(|(k, v)| *k == key && v == "1");
            let mut t = String::new();
            for ((k, v), (_, usual)) in a.iter().zip(section(s, &mut standard)) {
                let follows = (*k == "0v" && !separate("0g")) || (*k == "1v" && !separate("1g"));
                if *v != usual.write() && !follows {
                    t += &format!(";{k};{v}");
                }
            }
            for (_, k, v) in self.others.iter().filter(|o| o.0 == s) {
                t += &format!(";{k};{v}");
            }
            if s != '0' && (!t.is_empty() || s == 'P') {
                r.push(';');
                r.push(s);
            }
            r += &t;
        }
        r
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trace {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub opacity: f32,
    pub top: bool,
}

/// Strokes in pixels around (x, y). `shot` and `movement`: error in pixels; `minimum`: part of the firing error that already exists
/// standing still. `top`: only the upper line fades during the burst.
pub fn strokes(
    m: &CrosshairLayer,
    x: f32,
    y: f32,
    shot: f32,
    movement: f32,
    minimum: f32,
    top: f32,
) -> Vec<Trace> {
    let mut r = Vec::with_capacity(9);
    let (x, y) = (x.floor(), y.floor());
    let mut add = |x0, y0, x1, y1, opacity, top| {
        r.push(Trace {
            x0,
            y0,
            x1,
            y1,
            opacity,
            top,
        });
    };
    for l in [&m.inside, &m.outside] {
        if !l.shows || l.thickness <= 0.0 || l.opacity <= 0.0 {
            continue;
        }
        let least = if m.no_min_error { minimum } else { 0.0 };
        let outside = (l.offset
            + if l.shot {
                (shot - least).max(0.0) * l.firing_scale
            } else {
                0.0
            }
            + if l.movement {
                movement * l.movement_scale
            } else {
                0.0
            })
        .round();
        let (g, h) = (l.thickness, l.length);
        let v = if l.separate { l.vertical } else { l.length };
        // odd thickness has no exact middle on screen: the game moves the extra pixel up and to the left
        let odd = (g as i32 % 2) as f32;
        let a = (-g / 2.0).floor();
        if h > 0.0 {
            add(
                x + outside,
                y + a,
                x + outside + h,
                y + a + g,
                l.opacity,
                false,
            );
            add(
                x - outside - odd - h,
                y + a,
                x - outside - odd,
                y + a + g,
                l.opacity,
                false,
            );
        }
        if v > 0.0 {
            add(
                x + a,
                y + outside,
                x + a + g,
                y + outside + v,
                l.opacity,
                false,
            );
            if top > 0.0 {
                add(
                    x + a,
                    y - outside - odd - v,
                    x + a + g,
                    y - outside - odd,
                    l.opacity * top,
                    true,
                );
            }
        }
    }
    if m.point && m.dot_opacity > 0.0 {
        let (d, a) = (m.dot_thickness, -(m.dot_thickness / 2.0).ceil());
        add(x + a, y + a, x + a + d, y + a + d, m.dot_opacity, false);
    }
    r
}

/// Shotguns use a circle.
pub fn is_round(weapon: &str) -> bool {
    matches!(weapon, "Shorty" | "Bucky" | "Judge")
}

/// Spread from firing, in degrees: on each shot it goes past the real error and returns. Numbers from the game's crosshair files,
/// by weapon class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub per_angle: f32,
    pub minimum: f32,
    pub return_per_shot: f32,
    pub max_return: f32,
}

impl Jump {
    pub fn of(weapon: &str) -> Jump {
        let jump = |per_angle, minimum, return_per_shot| Jump {
            per_angle,
            minimum,
            return_per_shot,
            max_return: 0.25,
        };
        match weapon {
            w if is_round(w) => jump(25.0, 0.275, 200.0), // CircleCrosshairHud
            "Classic" | "Ghost" | "Bandit" | "Guardian" => jump(0.45, 0.9, 100.0), // FastSemiCrosshairHud
            "Sheriff" | "Marshal" | "Outlaw" | "Operator" => jump(0.45, 1.1, 100.0), // SlowSemiCrosshairHud
            _ => jump(0.45, 0.5, 100.0), // LineCrosshairHud
        }
    }

    pub fn openness(&self, error: f32, since_shot: f32, fire_rate: f32) -> f32 {
        let recovery = self
            .max_return
            .min(self.return_per_shot / 100.0 / fire_rate.max(0.1))
            .max(1e-3);
        error
            + self.minimum.max(error * self.per_angle / 100.0)
                * (1.0 - since_shot / recovery).clamp(0.0, 1.0)
    }
}

/// Degrees of rotation per mouse count. 0.07 is the number in the game's DefaultInput.ini; while aiming, it is divided by the zoom
/// and multiplied by the player's setting.
pub fn degrees_per_count(sens: f32, times: f32, magnification: f32) -> f32 {
    sens * 0.07 * times / magnification
}

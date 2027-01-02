//! What Blueprints do. A packaged game keeps them as small programs for Unreal's own machine, and here they are written out as
//! text that people and AI tools can read. Nothing is run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

use crate::bytes::Reader;
use crate::package::Package;
use crate::project::{Field, Project};
use crate::value::{Objects, Settings, Value};

/// A Blueprint's text is cut off after this many bytes.
const MOST: usize = 600_000;
/// Lists and texts inside a setting are cut off after so many entries.
const MOST_OF_A_LIST: usize = 40;

const PARAMETER: u64 = 0x80;
const OUT: u64 = 0x100;
const RETURN: u64 = 0x400;

/// A function, taken apart.
pub struct Function {
    pub name: String,
    pub flags: u32,
    pub fields: Vec<Field>,
    /// The function of the same name that it stands in for.
    pub over: String,
    /// What it does, one after another, with the places that the program counts in.
    pub steps: Vec<(u32, String)>,
    /// Places that something jumps to.
    pub marks: BTreeSet<u32>,
    /// For functions that only begin the event graph somewhere, where that is.
    pub begins: Option<u32>,
    /// Why its steps end too early.
    pub trouble: Option<String>,
}

struct Steps<'a> {
    r: Reader<'a>,
    p: &'a Package,
    /// The place as the program counts it in memory, where pointers and names are longer than in the file.
    at: u32,
    marks: BTreeSet<u32>,
    deep: usize,
}

/// What ends a list of expressions.
const ENDS: [u8; 10] = [0x15, 0x16, 0x30, 0x32, 0x3a, 0x3c, 0x3e, 0x40, 0x66, 0x53];

impl Steps<'_> {
    fn u8(&mut self) -> Result<u8, String> {
        self.at += 1;
        self.r.u8()
    }
    fn u16(&mut self) -> Result<u16, String> {
        self.at += 2;
        self.r.u16()
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.at += 4;
        self.r.i32()
    }
    fn place(&mut self) -> Result<u32, String> {
        self.at += 4;
        self.r.u32()
    }
    fn f32(&mut self) -> Result<f32, String> {
        self.at += 4;
        self.r.f32()
    }
    fn f64(&mut self) -> Result<f64, String> {
        self.at += 8;
        self.r.f64()
    }
    fn name(&mut self) -> Result<String, String> {
        self.at += 12;
        crate::package::name(&self.p.names, &mut self.r)
    }
    fn object(&mut self) -> Result<String, String> {
        self.at += 8;
        Ok(self.p.name(self.r.i32()?).to_string())
    }
    /// A function with the class it is in.
    fn function(&mut self) -> Result<String, String> {
        self.at += 8;
        let i = self.r.i32()?;
        let outer = self.p.import(i).map_or(0, |o| o.outer);
        let (name, outer) = (self.p.name(i), self.p.name(outer));
        Ok(if outer.is_empty() || outer.starts_with('/') { name.to_string() } else { format!("{}.{name}", outer.trim_start_matches("Default__")) })
    }
    fn setting(&mut self) -> Result<String, String> {
        self.at += 8;
        let mut path = vec![];
        for _ in 0..self.r.count(8)? {
            path.push(crate::package::name(&self.p.names, &mut self.r)?);
        }
        self.r.skip(4)?;
        Ok(if path.is_empty() { "?".into() } else { local(&path[0]) })
    }
    fn text(&mut self, wide: bool) -> Result<String, String> {
        let mut all = vec![];
        loop {
            let c = if wide { self.u16()? } else { self.u8()? as u16 };
            if c == 0 {
                break;
            }
            all.push(c);
        }
        Ok(format!("{:?}", if wide { String::from_utf16_lossy(&all) } else { all.iter().map(|c| *c as u8 as char).collect() }))
    }
    fn numbers(&mut self, n: usize, wide: bool) -> Result<String, String> {
        let all = (0..n).map(|_| if wide { self.f64() } else { self.f32().map(f64::from) }).collect::<Result<Vec<_>, _>>()?;
        Ok(all.iter().map(|v| plain(*v)).collect::<Vec<_>>().join(", "))
    }
    fn mark(&mut self, at: u32) -> String {
        self.marks.insert(at);
        format!("L{at}")
    }

    /// Everything up to the end of a list.
    fn list(&mut self, end: u8) -> Result<Vec<String>, String> {
        let mut out = vec![];
        loop {
            if self.r.data.get(self.r.at) == Some(&end) {
                self.u8()?;
                return Ok(out);
            }
            out.push(self.next()?);
        }
    }

    fn next(&mut self) -> Result<String, String> {
        self.deep += 1;
        if self.deep > 120 {
            return Err("a step goes too deep".into());
        }
        let out = self.step();
        self.deep -= 1;
        out
    }

    fn step(&mut self) -> Result<String, String> {
        let code = self.u8()?;
        let large = self.p.version.five(0);
        Ok(match code {
            0x00 | 0x01 | 0x02 | 0x48 | 0x6c => self.setting()?,
            0x04 => match self.next()?.as_str() {
                "" => "return".into(),
                v => format!("return {v}"),
            },
            0x06 => {
                let to = self.place()?;
                format!("goto {}", self.mark(to))
            }
            0x07 => {
                let to = self.place()?;
                let to = self.mark(to);
                format!("if not {} goto {to}", self.next()?)
            }
            0x09 => {
                self.u16()?;
                self.u8()?;
                format!("assert {}", self.next()?)
            }
            0x0b | 0x15 | 0x16 | 0x30 | 0x32 | 0x3a | 0x3c | 0x3e | 0x40 | 0x50 | 0x53 | 0x5a | 0x5e | 0x66 => String::new(),
            0x0c => {
                self.i32()?;
                String::new()
            }
            0x0f => {
                self.setting()?;
                self.set()?
            }
            0x11 => {
                self.setting()?;
                self.u8()?.to_string()
            }
            0x12 | 0x19 | 0x1a => {
                let of = self.next()?;
                self.place()?;
                self.setting()?;
                let what = self.next()?;
                format!("{of}.{what}")
            }
            0x13 | 0x2e | 0x52 | 0x54 | 0x55 => {
                let class = self.object()?;
                format!("cast<{}>({})", tidy(&class), self.next()?)
            }
            0x14 | 0x43 | 0x44 | 0x5f | 0x60 => self.set()?,
            0x17 => "self".into(),
            0x18 => {
                self.place()?;
                self.next()?
            }
            0x1b | 0x45 => {
                let name = self.name()?;
                self.call(&name)?
            }
            0x1c | 0x46 | 0x68 => {
                let name = self.function()?;
                self.call(&name)?
            }
            0x63 => {
                self.function()?;
                let mut all = self.list(0x16)?;
                if all.is_empty() {
                    return Err("an event has no name".into());
                }
                let what = all.remove(0);
                format!("broadcast {what}({})", all.join(", "))
            }
            0x1d => self.i32()?.to_string(),
            0x1e => plain(self.f32()? as f64),
            0x1f => self.text(false)?,
            0x34 => self.text(true)?,
            0x20 => tidy(&self.object()?),
            0x21 => format!("name {:?}", self.name()?),
            0x22 => format!("rotator(pitch, yaw, roll: {})", self.numbers(3, large)?),
            0x23 => format!("vector({})", self.numbers(3, large)?),
            0x41 => format!("vector({})", self.numbers(3, false)?),
            0x2b => format!("transform(turn: {}, place: {}, scale: {})", self.numbers(4, large)?, self.numbers(3, large)?, self.numbers(3, large)?),
            0x24 | 0x2c => self.u8()?.to_string(),
            0x25 => "0".into(),
            0x26 => "1".into(),
            0x27 => "true".into(),
            0x28 => "false".into(),
            0x29 => match self.u8()? {
                0 => "\"\"".into(),
                1 => {
                    let words = self.next()?;
                    self.next()?;
                    self.next()?;
                    words
                }
                2 | 3 => self.next()?,
                4 => {
                    self.object()?;
                    self.next()?;
                    format!("text from a table {}", self.next()?)
                }
                n => return Err(format!("there is no text of the kind {n}")),
            },
            0x2a | 0x2d => "none".into(),
            0x2f => {
                let of = self.object()?;
                self.i32()?;
                format!("{}{{{}}}", tidy(&of), self.list(0x30)?.join(", "))
            }
            0x31 => {
                let to = self.next()?;
                format!("{to} = [{}]", self.list(0x32)?.join(", "))
            }
            0x33 => self.setting()?,
            0x35 => {
                self.at += 8;
                self.r.i64()?.to_string()
            }
            0x36 => {
                self.at += 8;
                self.r.u64()?.to_string()
            }
            0x37 => plain(self.f64()?),
            0x38 => {
                // 70 and 71 in newer games only turn a number into a longer or shorter one.
                match self.u8()? {
                    0x46 | 0x47 => format!("bool({})", self.next()?),
                    _ => self.next()?,
                }
            }
            0x39 | 0x3b => {
                let to = self.next()?;
                self.i32()?;
                let all = self.list(code + 1)?;
                if code == 0x39 { format!("{to} = set[{}]", all.join(", ")) } else { format!("{to} = map[{}]", pairs(&all)) }
            }
            0x3d | 0x65 => {
                self.setting()?;
                self.i32()?;
                format!("[{}]", self.list(code + 1)?.join(", "))
            }
            0x3f => {
                self.setting()?;
                self.setting()?;
                self.i32()?;
                format!("map[{}]", pairs(&self.list(0x40)?))
            }
            0x42 => {
                let member = self.setting()?;
                format!("{}.{member}", self.next()?)
            }
            0x4b => format!("event {}", self.name()?),
            0x4c => {
                let to = self.place()?;
                format!("afterwards {}", self.mark(to))
            }
            0x4d => "end of this path".into(),
            0x4e => format!("goto the place {}", self.next()?),
            0x4f => format!("if not {} end of this path", self.next()?),
            0x51 => self.next()?,
            0x5b => {
                let to = self.place()?;
                self.mark(to)
            }
            0x5c => format!("bind {} to {}", self.next()?, self.next()?),
            0x62 => format!("unbind {} from {}", self.next()?, self.next()?),
            0x5d => format!("unbind everything from {}", self.next()?),
            0x61 => {
                let name = self.name()?;
                let (event, of) = (self.next()?, self.next()?);
                format!("{event} = {of}.{name}")
            }
            0x64 => {
                let to = self.setting()?;
                format!("{to} = {}", self.next()?)
            }
            0x67 | 0x6d => self.next()?,
            0x69 => {
                let n = self.u16()?;
                self.place()?;
                let of = self.next()?;
                let mut cases = vec![];
                for _ in 0..n {
                    let case = self.next()?;
                    self.place()?;
                    cases.push(format!("{case}: {}", self.next()?));
                }
                format!("choose by {of} {{{}, otherwise: {}}}", cases.join(", "), self.next()?)
            }
            0x6a => {
                if self.u8()? == 4 {
                    self.name()?;
                }
                String::new()
            }
            0x6b => format!("{}[{}]", self.next()?, self.next()?),
            0x70 => {
                self.i32()?;
                self.place()?;
                self.list(0x71)?.join("; ")
            }
            0x72 => format!("if not {} stop everything", self.next()?),
            n => return Err(format!("a step of the kind {n:#x} isn't known")),
        })
    }

    fn set(&mut self) -> Result<String, String> {
        let to = self.next()?;
        Ok(format!("{to} = {}", self.next()?))
    }

    fn call(&mut self, name: &str) -> Result<String, String> {
        let takes = self.list(0x16)?;
        let short = name.rsplit('.').next().unwrap_or(name);
        // The simple sums of Unreal's library read better as sums.
        if let [a, b] = &takes[..] {
            let word = short.split('_').next().unwrap_or(short);
            let sign = match word {
                "Add" => "+",
                "Subtract" => "-",
                "Multiply" => "*",
                "Divide" => "/",
                "Percent" => "%",
                "Less" => "<",
                "Greater" => ">",
                "LessEqual" => "<=",
                "GreaterEqual" => ">=",
                "EqualEqual" => "==",
                "NotEqual" => "!=",
                "BooleanAND" => "and",
                "BooleanOR" => "or",
                _ => "",
            };
            // `.ucas` archives don't say which class a function is in, so its name has to tell what it counts with.
            let kinds = ["Int", "Float", "Double", "Byte", "Vector", "Str", "Name", "Object", "Bool", "Text", "Rotator", "Class", "Color", "PreBool", "AND", "OR"];
            if !sign.is_empty() && (name.contains("Library.") || name == short && kinds.iter().any(|k| short.contains(k))) {
                return Ok(format!("({a} {sign} {b})"));
            }
        }
        if let ([a], "Not_PreBool") = (&takes[..], short) {
            return Ok(format!("(not {a})"));
        }
        Ok(format!("{}({})", tidy(name), takes.join(", ")))
    }
}

fn pairs(all: &[String]) -> String {
    all.chunks(2).map(|p| p.join(": ")).collect::<Vec<_>>().join(", ")
}
fn plain(v: f64) -> String {
    let short = (v * 1e6).round() / 1e6;
    if v.abs() > 1e-4 && v.abs() < 1e9 || v == 0.0 { format!("{}", if short == 0.0 { 0.0 } else { short }) } else { format!("{v:e}") }
}
/// Names of things that were made in the editor carry marks that only the editor needs.
fn tidy(name: &str) -> String {
    let name = name.strip_prefix("Default__").unwrap_or(name);
    // Settings of structures end with a number and a long mark: `Health_5_A1B2...`.
    if let Some((front, mark)) = name.rsplit_once('_')
        && mark.len() == 32
        && mark.bytes().all(|b| b.is_ascii_hexdigit())
        && let Some((front, number)) = front.rsplit_once('_')
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        return front.replace(' ', "_");
    }
    name.strip_suffix("_GEN_VARIABLE").unwrap_or(name).replace(' ', "_")
}

/// The names that the editor makes up for values on their way, a little shorter.
fn local(name: &str) -> String {
    let name = tidy(name);
    match name.strip_prefix("CallFunc_").or(name.strip_prefix("K2Node_")) {
        Some(n) => n.replace("_ReturnValue", "_result"),
        None => name,
    }
}

/// The marks of a function in words.
pub fn marks(flags: u32) -> Vec<&'static str> {
    let all = [
        (0x2000, "static"),
        (0x20_0000, "runs on the server"),
        (0x100_0000, "runs at the player that owns it"),
        (0x4000, "runs everywhere"),
        (0x80, "reliable"),
        (0x200, "console command"),
        (0x1000_0000, "changes nothing"),
        (0x4, "only on the server"),
        (0x8, "only for the picture"),
    ];
    all.into_iter().filter(|m| flags & m.0 != 0).map(|m| m.1).collect()
}

impl Project {
    /// What a function of a Blueprint does.
    pub fn function(&mut self, p: &Arc<Package>, at: usize) -> Result<Function, String> {
        let e = &p.exports[at];
        let mut o = Objects::new(p, self.maps(), e)?;
        o.object("Function", e)?;
        let mut r = Reader { data: &p.data[..e.at + e.size], at: o.r.at };
        let (over, fields) = self.fields(p, &mut r)?;
        let (long, size) = (r.i32()?, r.count(1)?);
        let start = r.at;
        let mut s = Steps { r: Reader { data: &p.data[..start + size], at: start }, p, at: 0, marks: BTreeSet::new(), deep: 0 };
        let (mut steps, mut trouble) = (vec![], None);
        while s.r.left() > 0 {
            let at = s.at;
            let code = s.r.data[s.r.at];
            match s.next() {
                Ok(t) if t.is_empty() && ENDS.contains(&code) => {}
                Ok(t) => steps.push((at, t)),
                Err(e) => {
                    trouble = Some(e);
                    break;
                }
            }
        }
        if trouble.is_none() && s.at as i32 != long {
            trouble = Some(format!("its steps take {} places and not {long}", s.at));
        }
        r.skip(size)?;
        let flags = r.u32()?;
        if flags & 0x40 != 0 && !self.version.five(0) {
            r.skip(2)?;
        }
        // An event of the event graph is a function that only jumps into it.
        let begins = steps.iter().find_map(|(_, t)| t.strip_prefix("ExecuteUbergraph_")?.split_once('(')?.1.strip_suffix(')')?.parse().ok());
        Ok(Function { name: e.name.clone(), flags, fields, over: p.name(over).to_string(), steps, marks: s.marks, begins, trouble })
    }

    /// The settings of an object in lines of their own.
    fn lines(&self, out: &mut String, p: &Package, s: &Settings, front: &str) {
        for (name, index, v) in &s.0 {
            let Some(v) = words(p, v, 0) else { continue };
            let place = if *index > 0 { format!("[{index}]") } else { String::new() };
            let _ = writeln!(out, "{front}{}{place} = {v}", tidy(name));
        }
    }

    /// A whole Blueprint as text: what it is built on, its variables, parts and settings, and what its functions do.
    /// Also gives back how many functions there are, and how many of them could only be read in part.
    pub fn blueprint(&mut self, p: &Arc<Package>, at: usize) -> Result<(String, usize, usize), String> {
        let e = p.exports[at].clone();
        let class = p.class(&e).to_string();
        let mut o = Objects::new(p, self.maps(), &e)?;
        o.object(&class, &e)?;
        let mut r = Reader { data: &p.data[..e.at + e.size], at: o.r.at };
        let (parent, fields) = self.fields(p, &mut r)?;
        let mut out = String::new();
        let own = at as i32 + 1;
        let _ = writeln!(out, "{} {}\nis a {} ({})\nfrom {}\n", if class == "BlueprintGeneratedClass" { "Blueprint" } else { class.trim_end_matches("GeneratedClass") }, tidy(&e.name), tidy(p.name(parent)), p.home(parent).unwrap_or("this file"), p.path);

        let shown: Vec<&Field> = fields.iter().filter(|f| f.name != "UberGraphFrame").collect();
        if !shown.is_empty() {
            let _ = writeln!(out, "VARIABLES");
            for f in shown {
                let _ = writeln!(out, "  {}: {}{}", tidy(&f.name), tidy(&f.words), setting_marks(f.flags, f.notify.as_deref()));
            }
            out.push('\n');
        }

        // The object that carries the settings every new one starts with.
        let template = p.exports.iter().position(|x| x.name.starts_with("Default__") && x.class == own);
        if let Some(d) = template
            && let Ok((s, _)) = self.read(p, d)
            && !s.0.is_empty()
        {
            let _ = writeln!(out, "STARTS WITH");
            self.lines(&mut out, p, &s, "  ");
            out.push('\n');
        }
        let inside = |p: &Package, mut i: i32| {
            for _ in 0..20 {
                if i == own || template.is_some_and(|d| i == d as i32 + 1) {
                    return true;
                }
                let Some(e) = p.export(i) else { break };
                i = e.outer;
            }
            false
        };
        let mut head = false;
        for i in 0..p.exports.len() {
            let x = &p.exports[i];
            let class = p.class(x).to_string();
            if i == at || Some(i) == template || !inside(p, x.outer) || class == "Function" || out.len() > MOST {
                continue;
            }
            let Ok((s, _)) = self.read(p, i) else { continue };
            if !head {
                let _ = writeln!(out, "PARTS");
                head = true;
            }
            let _ = writeln!(out, "  {} ({})", tidy(&x.name), tidy(&class));
            self.lines(&mut out, p, &s, "    ");
        }
        if head {
            out.push('\n');
        }

        let mut all = vec![];
        let (mut count, mut partly) = (0, 0);
        for i in 0..p.exports.len() {
            if p.exports[i].outer != own || p.class(&p.exports[i]) != "Function" {
                continue;
            }
            count += 1;
            match self.function(p, i) {
                Ok(f) => {
                    partly += f.trouble.is_some() as usize;
                    all.push(f);
                }
                Err(e) => {
                    partly += 1;
                    let _ = writeln!(out, "FUNCTION {} can't be read: {e}\n", p.exports[i].name);
                }
            }
        }
        // Where the events begin inside the event graph.
        let mut events: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for f in &all {
            if let Some(b) = f.begins {
                events.entry(b).or_default().push(head_of(f));
            }
        }
        for f in all.iter().filter(|f| f.begins.is_none()) {
            if out.len() > MOST {
                let _ = writeln!(out, "... and more that is left out here");
                break;
            }
            let graph = f.name.starts_with("ExecuteUbergraph_");
            let _ = writeln!(out, "{}", if graph { "EVENT GRAPH".to_string() } else { format!("FUNCTION {}", head_of(f)) });
            for (at, t) in &f.steps {
                if graph && let Some(e) = events.get(at) {
                    e.iter().for_each(|e| out.push_str(&format!("\n EVENT {e}\n")));
                }
                if f.marks.contains(at) {
                    let _ = writeln!(out, " L{at}:");
                }
                if !t.is_empty() && !(graph && t.starts_with("goto the place EntryPoint")) {
                    let _ = writeln!(out, "    {t}");
                }
            }
            if let Some(t) = &f.trouble {
                let _ = writeln!(out, "    (the rest can't be read: {t})");
            }
            out.push('\n');
        }
        Ok((out, count, partly))
    }

    /// Is this package mostly numbers and choices that the game's rules go by? `own` knows the game's own C++ modules.
    pub fn is_data(&self, p: &Package, own: impl Fn(&str) -> bool) -> bool {
        const KINDS: [&str; 18] = [
            "DataTable", "CompositeDataTable", "CurveTable", "UserDefinedEnum", "UserDefinedStruct", "CurveFloat", "CurveVector", "CurveLinearColor", "InputAction",
            "InputMappingContext", "BehaviorTree", "BlackboardData", "EnvQuery", "StateTree", "GameplayEffect", "GameplayAbility", "PhysicalMaterial", "DataRegistry",
        ];
        p.path.ends_with(".uasset")
            && p.exports.iter().filter(|e| e.outer == 0).any(|e| {
                let class = p.class(e);
                let home = p.home(e.class).unwrap_or_default();
                KINDS.contains(&class) || home.strip_prefix("/Script/").map_or(!home.is_empty() && !home.contains("Engine/Content"), &own)
            })
    }

    /// Everything that a package holds as settings: tables, lists of choices, and objects that carry the game's numbers.
    pub fn data(&mut self, p: &Arc<Package>) -> String {
        let mut out = format!("from {}\n\n", p.path);
        for at in 0..p.exports.len() {
            let e = p.exports[at].clone();
            let class = p.class(&e).to_string();
            if out.len() > MOST {
                let _ = writeln!(out, "... and more that is left out here");
                break;
            }
            let _ = writeln!(out, "{} ({})", tidy(&e.name), tidy(&class));
            match self.read(p, at) {
                Ok((s, end)) => {
                    self.lines(&mut out, p, &s, "  ");
                    let more = match class.as_str() {
                        "DataTable" => self.table(&mut out, p, at, &s, end),
                        "UserDefinedEnum" => choices(&mut out, p, at, end),
                        "UserDefinedStruct" => self.variables(&mut out, p, at, end),
                        _ => Ok(()),
                    };
                    if let Err(e) = more {
                        let _ = writeln!(out, "  (the rest can't be read: {e})");
                    }
                }
                Err(e) => drop(writeln!(out, "  (it can't be read: {e})")),
            }
            out.push('\n');
        }
        out
    }

    fn variables(&mut self, out: &mut String, p: &Arc<Package>, at: usize, from: usize) -> Result<(), String> {
        let e = &p.exports[at];
        for f in self.fields(p, &mut Reader { data: &p.data[..e.at + e.size], at: from })?.1 {
            let _ = writeln!(out, "  {}: {}", tidy(&f.name), tidy(&f.words));
        }
        Ok(())
    }

    fn table(&mut self, out: &mut String, p: &Arc<Package>, at: usize, s: &Settings, from: usize) -> Result<(), String> {
        let of = s.object("RowStruct").ok_or("it doesn't say what its rows are")?;
        let kind = self.kind(p, of)?;
        let mut o = Objects::new(p, self.maps(), &p.exports[at])?;
        o.r.at = from;
        for _ in 0..o.r.count(8)? {
            let name = o.name()?;
            let row = o.settings(&kind)?;
            let _ = writeln!(out, "  row {name}");
            self.lines(out, p, &row, "    ");
        }
        Ok(())
    }
}

fn choices(out: &mut String, p: &Package, at: usize, from: usize) -> Result<(), String> {
    let e = &p.exports[at];
    let mut r = Reader { data: &p.data[..e.at + e.size], at: from };
    for _ in 0..r.count(16)? {
        let name = crate::package::name(&p.names, &mut r)?;
        let _ = writeln!(out, "  {} {}", r.i64()?, name.rsplit("::").next().unwrap_or(&name));
    }
    Ok(())
}

/// A function's first line: its name, what it takes and gives back, and its marks.
fn head_of(f: &Function) -> String {
    let show = |f: &Field| format!("{}: {}", tidy(&f.name), tidy(&f.words));
    let takes: Vec<String> = f.fields.iter().filter(|x| x.flags & PARAMETER != 0 && x.flags & (OUT | RETURN) == 0).map(show).collect();
    let gives: Vec<String> = f.fields.iter().filter(|x| x.flags & PARAMETER != 0 && x.flags & (OUT | RETURN) != 0).map(show).collect();
    let mut out = format!("{}({})", f.name, takes.join(", "));
    if !gives.is_empty() {
        let _ = write!(out, " gives {}", gives.join(", "));
    }
    let mut marks: Vec<String> = marks(f.flags).into_iter().map(String::from).collect();
    if !f.over.is_empty() {
        marks.push("in place of its parent's".into());
    }
    if !marks.is_empty() {
        let _ = write!(out, "  [{}]", marks.join(", "));
    }
    out
}

/// The marks of a setting in words, for the end of its line.
pub fn setting_marks(flags: u64, notify: Option<&str>) -> String {
    let all = [(0x20, "sent to other players"), (0x100_0000, "saved"), (0x4000, "from the settings files"), (0x1000_0000, "event")];
    let mut out: Vec<String> = all.into_iter().filter(|m| flags & m.0 != 0).map(|m| m.1.into()).collect();
    out.extend(notify.map(|n| format!("calls {n} when it arrives")));
    if out.is_empty() { String::new() } else { format!("  [{}]", out.join(", ")) }
}

/// A value as text. Nothing for what Railshot can't read.
fn words(p: &Package, v: &Value, deep: usize) -> Option<String> {
    if deep > 8 {
        return Some("...".into());
    }
    let some = |all: Vec<String>, n: usize| if n > MOST_OF_A_LIST { format!("{}, ... {n} in all", all.join(", ")) } else { all.join(", ") };
    Some(match v {
        Value::Zero => "0".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(n) => plain(*n),
        Value::Numbers(n) => format!("({})", some(n.iter().take(MOST_OF_A_LIST).map(|n| plain(*n)).collect(), n.len())),
        Value::Text(t) if t.chars().count() > 2000 => format!("{:?}...", t.chars().take(2000).collect::<String>()),
        Value::Text(t) => format!("{t:?}"),
        Value::Object(0) => "none".into(),
        Value::Object(i) => match p.home(*i) {
            Some(home) if !home.starts_with("/Script/") => format!("{} (from {home})", tidy(p.name(*i))),
            _ => tidy(p.name(*i)),
        },
        Value::Struct(s) => format!("{{{}}}", s.0.iter().filter_map(|(n, _, v)| Some(format!("{}: {}", tidy(n), words(p, v, deep + 1)?))).collect::<Vec<_>>().join(", ")),
        Value::List(all) => format!("[{}]", some(all.iter().take(MOST_OF_A_LIST).filter_map(|v| words(p, v, deep + 1)).collect(), all.len())),
        Value::Map(all) => format!("{{{}}}", some(all.iter().take(MOST_OF_A_LIST).filter_map(|(k, v)| Some(format!("{}: {}", words(p, k, deep + 1)?, words(p, v, deep + 1)?))).collect(), all.len())),
        Value::Other => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::{Import, Version};

    #[test]
    fn steps_are_written_as_people_would() {
        let import = |name: &str, outer| Import { name: name.into(), outer, ..Default::default() };
        let p = Package {
            path: String::new(),
            version: Version(5, 4),
            files: (522, 1012),
            names: vec!["Health".into(), "Die".into()],
            imports: vec![import("KismetMathLibrary", 0), import("LessEqual_IntInt", -1)],
            exports: vec![],
            bulk: vec![],
            short: true,
            data: vec![],
            bulk_start: 0,
            in_store: false,
        };
        // if not (Health <= 0) goto L46, Die(), and the end.
        let mut code = vec![0x07, 46, 0, 0, 0, 0x68];
        code.extend((-2i32).to_le_bytes());
        code.push(0x01);
        code.extend([1i32, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
        code.extend([0x25, 0x16, 0x1b]);
        code.extend([1i32, 0].iter().flat_map(|v| v.to_le_bytes()));
        code.extend([0x16, 0x04, 0x0b, 0x53]);
        let mut s = Steps { r: Reader::new(&code), p: &p, at: 0, marks: BTreeSet::new(), deep: 0 };
        assert_eq!(s.next().unwrap(), "if not (Health <= 0) goto L46");
        assert_eq!(s.next().unwrap(), "Die()");
        assert_eq!(s.next().unwrap(), "return");
        assert!(s.marks.contains(&46));
        // A file that ends too early is an error and nothing worse.
        for n in 0..code.len() {
            let mut s = Steps { r: Reader::new(&code[..n]), p: &p, at: 0, marks: BTreeSet::new(), deep: 0 };
            while s.r.left() > 0 && s.next().is_ok() {}
        }
    }
}

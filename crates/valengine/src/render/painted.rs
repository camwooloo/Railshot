//! The programs that the game paints the surfaces of a map with. The map file brings them as the extractor of the original rewrote them, in a
//! small part of HLSL: one line for each instruction of the compiled program. Here they become WGSL.
use crate::assets::reader::Result;
use std::fmt::Write;

/// What a program reads from its material, by the numbers in their names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Needs {
    /// Of each texture, whether it is a cube.
    pub cubes: Vec<bool>,
    pub samplers: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Float,
    Int,
    Uint,
    Bool,
    /// A number as it stands in the text: it becomes what stands next to it.
    Plain,
}

/// A part of a formula, already in WGSL.
#[derive(Clone, Debug)]
struct Value {
    text: String,
    kind: Kind,
    width: usize,
    /// Of a single number that is known: its bits.
    known: Option<u32>,
}

impl Value {
    fn new(text: String, kind: Kind, width: usize) -> Self {
        Self {
            text,
            kind,
            width,
            known: None,
        }
    }

    fn is(mut self, kind: Kind) -> Self {
        if self.kind == Kind::Plain && kind != Kind::Plain {
            self.kind = kind;
            let n = self.known.unwrap_or(0);
            self.text = match kind {
                Kind::Float => format!("{n}.0"),
                Kind::Int => format!("{n}i"),
                Kind::Bool => (n != 0).to_string(),
                _ => format!("{n}u"),
            };
        }
        self
    }

    fn wide(mut self, width: usize) -> Result<Self> {
        if self.width == width {
            return Ok(self);
        }
        if self.width != 1 {
            return Err(format!("{} numbers where {width} belong", self.width));
        }
        self.text = format!("{}({})", type_of(self.kind, width), self.text);
        self.width = width;
        Ok(self)
    }
}

fn type_of(kind: Kind, width: usize) -> String {
    let (one, letter) = match kind {
        Kind::Float => ("f32", "f"),
        Kind::Int => ("i32", "i"),
        Kind::Bool => ("bool", "<bool>"),
        _ => ("u32", "u"),
    };
    if width == 1 {
        one.into()
    } else {
        format!("vec{width}{letter}")
    }
}

/// Both as the same kind and as many numbers.
fn alike(a: Value, b: Value) -> Result<(Value, Value)> {
    let kind = match (a.kind, b.kind) {
        (Kind::Plain, Kind::Plain) => Kind::Uint,
        (Kind::Plain, k) | (k, _) => k,
    };
    let (a, b) = (a.is(kind), b.is(kind));
    if a.kind != b.kind {
        return Err(format!(
            "{:?} next to {:?}: {} and {}",
            a.kind, b.kind, a.text, b.text
        )
        .into());
    }
    let width = a.width.max(b.width);
    Ok((a.wide(width)?, b.wide(width)?))
}

fn pieces(line: &str) -> Result<Vec<&str>> {
    let b = line.as_bytes();
    let (mut all, mut at) = (Vec::new(), 0);
    while at < b.len() {
        let from = at;
        if b[at].is_ascii_whitespace() {
            at += 1;
            continue;
        }
        if b[at].is_ascii_alphanumeric() || b[at] == b'_' {
            while at < b.len() && (b[at].is_ascii_alphanumeric() || b[at] == b'_') {
                at += 1;
            }
        } else if matches!(
            b.get(at..at + 2),
            Some(b"==" | b"!=" | b">=" | b"<=" | b"<<" | b">>")
        ) {
            at += 2;
        } else if b"()[]{}.,;=?:+-*/<>&|^~".contains(&b[at]) {
            at += 1;
        } else {
            return Err("an unknown sign in a program of the map".into());
        }
        all.push(&line[from..at]);
    }
    Ok(all)
}

struct Formula<'a> {
    all: Vec<&'a str>,
    at: usize,
    needs: &'a mut Needs,
}

/// How strongly each sign binds, as in C.
fn strength(sign: &str) -> u8 {
    match sign {
        "*" | "/" => 9,
        "+" | "-" => 8,
        "<<" | ">>" => 7,
        "<" | ">" | "<=" | ">=" => 6,
        "==" | "!=" => 5,
        "&" => 4,
        "^" => 3,
        "|" => 2,
        _ => 0,
    }
}

impl<'a> Formula<'a> {
    fn peek(&self) -> &'a str {
        self.all.get(self.at).copied().unwrap_or("")
    }

    fn next(&mut self) -> &'a str {
        let s = self.peek();
        self.at += 1;
        s
    }

    fn expect(&mut self, what: &str) -> Result<()> {
        let s = self.next();
        if s == what {
            Ok(())
        } else {
            Err(format!("{what} missing before {s}"))
        }
    }

    fn number(&mut self) -> Result<usize> {
        let s = self.next();
        s.parse().map_err(|_| format!("{s} is no number"))
    }

    fn whole(&mut self) -> Result<Value> {
        let when = self.chain(1)?;
        if self.peek() != "?" {
            return Ok(when);
        }
        self.next();
        let yes = self.whole()?;
        self.expect(":")?;
        let no = self.whole()?;
        let (yes, no) = alike(yes, no)?;
        let width = yes.width.max(when.width);
        let (yes, no) = (yes.wide(width)?, no.wide(width)?);
        if when.kind != Kind::Bool {
            return Err("a choice without a condition".into());
        }
        let when = when.wide(width)?;
        let text = format!("select({}, {}, {})", no.text, yes.text, when.text);
        Ok(Value::new(text, yes.kind, width))
    }

    fn chain(&mut self, least: u8) -> Result<Value> {
        let mut a = self.part()?;
        loop {
            let sign = self.peek();
            let s = strength(sign);
            if s < least || s == 0 {
                return Ok(a);
            }
            self.next();
            let b = self.chain(s + 1)?;
            if s == 7 {
                // the processor of the graphics card only looks at the last five bits
                let a1 = a.is(Kind::Uint);
                let b = b.is(Kind::Uint).wide(a1.width)?;
                let m = Value::new("31u".into(), Kind::Uint, 1).wide(a1.width)?;
                let text = format!("({} {sign} ({} & {}))", a1.text, b.text, m.text);
                a = Value::new(text, a1.kind, a1.width);
                continue;
            }
            let (x, y) = alike(a, b)?;
            let kind = if matches!(s, 5 | 6) {
                Kind::Bool
            } else {
                x.kind
            };
            a = Value::new(format!("({} {sign} {})", x.text, y.text), kind, x.width);
        }
    }

    /// One part, with what goes before it and the letters after it.
    fn part(&mut self) -> Result<Value> {
        let s = self.peek();
        if s == "-" || s == "~" {
            self.next();
            let a = self.part()?.is(Kind::Int);
            if a.kind == Kind::Bool || (s == "~" && a.kind == Kind::Float) {
                return Err("a sign that does not belong there".into());
            }
            // no sign of its own in WGSL
            let text = if s == "-" && a.kind == Kind::Uint {
                format!("({} - {})", type_of(a.kind, a.width) + "()", a.text)
            } else {
                format!("({s}({}))", a.text)
            };
            return Ok(Value::new(text, a.kind, a.width));
        }
        let mut a = if s == "(" {
            self.next();
            if let Some((kind, width)) = type_named(self.peek())
                && self.all.get(self.at + 1) == Some(&")")
            {
                self.at += 2;
                let a = self.part()?.is(Kind::Uint);
                let text = format!("{}({})", type_of(kind, a.width), a.text);
                if a.width != width && a.width != 1 {
                    return Err("a change of kind with other numbers".into());
                }
                return Value::new(text, kind, a.width).wide(width);
            }
            let a = self.whole()?;
            self.expect(")")?;
            a
        } else {
            self.name()?
        };
        while self.peek() == "." {
            self.next();
            a = letters(a, self.next())?;
        }
        Ok(a)
    }

    fn inside(&mut self) -> Result<Vec<Value>> {
        self.expect("(")?;
        let mut all = vec![self.whole()?];
        while self.peek() == "," {
            self.next();
            all.push(self.whole()?);
        }
        self.expect(")")?;
        Ok(all)
    }

    fn place(&mut self, name: &str) -> Result<Value> {
        self.expect("[")?;
        let n = self.number()?;
        self.expect("]")?;
        Ok(Value::new(format!("{name}[{n}]"), Kind::Float, 4))
    }

    fn name(&mut self) -> Result<Value> {
        let s = self.next();
        if s.starts_with(|c: char| c.is_ascii_digit()) {
            let (digits, sure) = s.strip_suffix('u').map_or((s, false), |d| (d, true));
            let (digits, sure, base) = match digits.strip_prefix("0x") {
                Some(d) => (d, true, 16),
                None => (digits, sure, 10),
            };
            let n = u32::from_str_radix(digits, base).map_err(|_| format!("{s} is no number"))?;
            let kind = if sure { Kind::Uint } else { Kind::Plain };
            let mut v = Value::new(format!("{n}u"), kind, 1);
            v.known = Some(n);
            return Ok(v);
        }
        let float4 = |t: &str| Ok(Value::new(t.into(), Kind::Float, 4));
        match s {
            "view" => return self.place("p_view"),
            "m" => return self.place("p_numbers"),
            "place" => return self.place("p_place"),
            "sunlight" => return self.place("p_sun"),
            "baked" => return self.place("p_baked"),
            "w" => return float4("w"),
            "o0" => return Ok(Value::new("o0".into(), Kind::Uint, 4)),
            "q" => {
                self.expect(".")?;
                let of = self.next();
                return match of {
                    "uv01" | "uv23" | "color" | "baked" | "world" | "tangent" | "normal" | "at" => {
                        float4(&format!("q.{of}"))
                    }
                    "front" => Ok(Value::new("q.front".into(), Kind::Uint, 1)),
                    _ => Err(format!("{of} is not there")),
                };
            }
            _ => {}
        }
        if let Some(n) = s.strip_prefix('r')
            && n.parse::<u16>().is_ok()
        {
            return Ok(Value::new(s.into(), Kind::Uint, 4));
        }
        if self.peek() == "." {
            return self.picture(s);
        }
        if let Some((kind, width)) = type_named(s) {
            let all = self.inside()?;
            let all: Vec<_> = all.into_iter().map(|a| a.is(kind)).collect();
            let n: usize = all.iter().map(|a| a.width).sum();
            if n != width || all.iter().any(|a| a.kind != kind) {
                return Err("other numbers than belong together".into());
            }
            // the infinite ones would be refused as soon as they are read as numbers
            let text: Vec<_> = (all.iter())
                .map(|a| match a.known {
                    Some(n) if !f32::from_bits(n).is_finite() => format!("p_bits({n}u)"),
                    _ => a.text.clone(),
                })
                .collect();
            let text = format!("{}({})", type_of(kind, width), text.join(", "));
            return Ok(Value::new(text, kind, width));
        }
        let mut all = self.inside()?;
        let one = |f: &str, a: Value| {
            let a = a.is(Kind::Float);
            Ok(Value::new(format!("{f}({})", a.text), a.kind, a.width))
        };
        let Some(b) = all.pop() else {
            return Err("nothing inside".into());
        };
        match (s, all.pop()) {
            ("asuint" | "asint" | "asfloat", None) => {
                let kind = match s {
                    "asuint" => Kind::Uint,
                    "asint" => Kind::Int,
                    _ => Kind::Float,
                };
                let b = b.is(Kind::Uint);
                if b.kind == kind {
                    return Ok(b);
                }
                let mut b = b;
                if kind == Kind::Float
                    && let Some(n) = b.known
                {
                    let width = std::mem::replace(&mut b.width, 1);
                    (b.text, b.kind) = (float(n), kind);
                    return b.wide(width);
                }
                let text = format!("bitcast<{}>({})", type_of(kind, b.width), b.text);
                Ok(Value::new(text, kind, b.width))
            }
            ("rsqrt", None) => one("inverseSqrt", b),
            ("frac", None) => one("fract", b),
            ("ddx", None) => one("dpdx", b),
            ("ddy", None) => one("dpdy", b),
            ("rcp", None) => {
                let b = b.is(Kind::Float);
                Ok(Value::new(
                    format!("(1.0 / {})", b.text),
                    Kind::Float,
                    b.width,
                ))
            }
            ("saturate" | "abs" | "exp2" | "log2" | "sqrt" | "floor" | "ceil" | "round", None)
            | ("trunc" | "sin" | "cos", None) => one(s, b),
            ("min" | "max", Some(a)) => {
                let (a, b) = alike(a, b)?;
                Ok(Value::new(
                    format!("{s}({}, {})", a.text, b.text),
                    a.kind,
                    a.width,
                ))
            }
            ("dot", Some(a)) => {
                let (a, b) = alike(a, b)?;
                Ok(Value::new(
                    format!("dot({}, {})", a.text, b.text),
                    a.kind,
                    1,
                ))
            }
            _ => Err(format!("{s} is not known")),
        }
    }

    fn picture(&mut self, s: &str) -> Result<Value> {
        let needs = &mut *self.needs;
        let mut need = |n: &str, cube: bool| -> Result<String> {
            let n: usize = n.parse().map_err(|_| format!("{s} is not there"))?;
            if n >= 12 {
                return Err("too many textures".into());
            }
            needs
                .cubes
                .resize(needs.cubes.len().max(n + 1), Default::default());
            needs.cubes[n] = cube;
            Ok(format!("p_picture{n}"))
        };
        let (name, cube) = match s {
            "tTo" => ("t_ao".into(), false),
            "tLight" => ("t_light".into(), false),
            _ if s.starts_with("tp") => (need(&s[2..], false)?, false),
            _ if s.starts_with("cp") => (need(&s[2..], true)?, true),
            _ => return Err(format!("{s} is not there")),
        };
        self.expect(".")?;
        let how = self.next();
        self.expect("(")?;
        let with = self.next();
        let sampler = match with.strip_prefix("sp").map(str::parse::<usize>) {
            Some(Ok(n)) if n < 8 => {
                self.needs.samplers = self.needs.samplers.max(n + 1);
                format!("p_mix{n}")
            }
            None if with == "s2" => "s_edge".into(),
            None if with == "s0" => "s_game".into(),
            _ => return Err(format!("{with} is not there")),
        };
        let mut text = String::new();
        let width = if cube { 3 } else { 2 };
        let mut n = 0;
        while self.peek() == "," {
            self.next();
            let a = self.whole()?.is(Kind::Float);
            let wide = if n == 0 || how == "SampleGrad" {
                width
            } else {
                1
            };
            if a.kind != Kind::Float || a.width != wide {
                return Err("a texture that is read at no place".into());
            }
            text += ", ";
            text += &a.text;
            n += 1;
        }
        self.expect(")")?;
        let (how, parts) = match how {
            "Sample" => ("textureSample", 1),
            "SampleBias" => ("textureSampleBias", 2),
            "SampleLevel" => ("textureSampleLevel", 2),
            "SampleGrad" => ("textureSampleGrad", 3),
            _ => return Err(format!("{how} is not known")),
        };
        if n != parts {
            return Err("a texture that is read in another way".into());
        }
        Ok(Value::new(
            format!("{how}({name}, {sampler}{text})"),
            Kind::Float,
            4,
        ))
    }
}

fn type_named(s: &str) -> Option<(Kind, usize)> {
    let (kind, rest) = if let Some(r) = s.strip_prefix("float") {
        (Kind::Float, r)
    } else if let Some(r) = s.strip_prefix("uint") {
        (Kind::Uint, r)
    } else {
        (Kind::Int, s.strip_prefix("int")?)
    };
    match rest {
        "" => Some((kind, 1)),
        "2" | "3" | "4" => Some((kind, usize::from(rest.as_bytes()[0] - b'0'))),
        _ => None,
    }
}

fn letters(a: Value, of: &str) -> Result<Value> {
    let right = (1..=4).contains(&of.len())
        && of
            .chars()
            .all(|c| "xyzw".find(c).is_some_and(|k| k < a.width));
    if !right {
        return Err(format!("{of} of {} numbers", a.width));
    }
    if a.width == 1 {
        return a.is(Kind::Uint).wide(of.len());
    }
    if of == &"xyzw"[..a.width] {
        return Ok(a);
    }
    Ok(Value::new(format!("{}.{of}", a.text), a.kind, of.len()))
}

/// A number from its bits. The infinite ones and those that are none come from a function, because WGSL takes no such number in its text.
fn float(bits: u32) -> String {
    let f = f32::from_bits(bits);
    if f.is_finite() && (f != 0.0 || bits == 0) {
        format!("{f:?}f")
    } else {
        format!("bitcast<f32>(p_bits({bits}u))")
    }
}

/// The body of a function that leaves the color in `o0`, and what it reads. Only what stands in the programs of the maps is known: with
/// anything else the material is drawn without its program.
pub fn wgsl(program: &str) -> Result<(String, Needs)> {
    let (mut out, mut needs) = (String::new(), Needs::default());
    let mut open = 0i32;
    for line in program.lines() {
        let all = pieces(line)?;
        if all.is_empty() {
            continue;
        }
        let mut f = Formula {
            all,
            at: 0,
            needs: &mut needs,
        };
        while !f.peek().is_empty() {
            statement(&mut f, &mut out, &mut open)?;
        }
    }
    if open != 0 {
        return Err("a program of the map cut short".into());
    }
    Ok((out, needs))
}

fn statement(f: &mut Formula, out: &mut String, open: &mut i32) -> Result<()> {
    match f.peek() {
        ";" => {
            f.next();
            return Ok(());
        }
        "}" => {
            f.next();
            *open -= 1;
            if *open < 0 {
                return Err("a program of the map with one end too many".into());
            }
            if f.peek() == "else" {
                f.next();
                f.expect("{")?;
                *open += 1;
                out.push_str("} else {\n");
            } else {
                out.push_str("}\n");
            }
            return Ok(());
        }
        "{" => {
            f.next();
            *open += 1;
            out.push_str("{\n");
            return Ok(());
        }
        "if" => {
            f.next();
            f.expect("(")?;
            let when = f.whole()?;
            f.expect(")")?;
            if when.kind != Kind::Bool || when.width != 1 {
                return Err("a condition of several numbers".into());
            }
            if f.peek() == "{" {
                f.next();
                *open += 1;
                let _ = writeln!(out, "if {} {{", when.text);
            } else {
                for s in ["gone", "=", "true", ";"] {
                    f.expect(s)?;
                }
                let _ = writeln!(out, "if {} {{ p_gone = true; }}", when.text);
            }
            return Ok(());
        }
        _ => {}
    }
    if let Some((kind, 4)) = type_named(f.peek()) {
        f.next();
        let name = f.next();
        let known = name == "w"
            || name
                .strip_prefix('r')
                .is_some_and(|n| n.parse::<u16>().is_ok());
        if !known {
            return Err(format!("{name} is not known"));
        }
        for s in ["=", "0", ";"] {
            f.expect(s)?;
        }
        let _ = writeln!(out, "var {name} = {}();", type_of(kind, 4));
        return Ok(());
    }
    // where it goes
    let to = f.next();
    let kind = if to == "w" { Kind::Float } else { Kind::Uint };
    let register = to
        .strip_prefix('r')
        .is_some_and(|n| n.parse::<u16>().is_ok());
    if !(register || to == "w" || to == "o0") {
        return Err(format!("{to} cannot be changed"));
    }
    f.expect(".")?;
    let at = f.next();
    if at.is_empty() || at.len() > 4 || !at.chars().all(|c| "xyzw".contains(c)) {
        return Err(format!("{at} is no part of it"));
    }
    f.expect("=")?;
    let v = f.whole()?.is(kind);
    f.expect(";")?;
    if v.kind != kind {
        return Err(format!("another kind of number for {to}"));
    }
    let v = v.wide(at.len())?;
    if at == "xyzw" {
        let _ = writeln!(out, "{to} = {};", v.text);
    } else if at.len() == 1 {
        let _ = writeln!(out, "{to}.{at} = {};", v.text);
    } else {
        let _ = write!(out, "{{ let t = {};", v.text);
        for (k, c) in at.chars().enumerate() {
            let _ = write!(out, " {to}.{c} = t.{};", &"xyzw"[k..=k]);
        }
        out.push_str(" }\n");
    }
    Ok(())
}

/// The whole shader of a program: what every surface of the scene has, and around the program what it expects from the engine.
pub fn shader(program: &str) -> Result<(String, Needs)> {
    let (body, needs) = wgsl(program)?;
    let mut text = String::from(include_str!("scene.wgsl"));
    for (k, cube) in needs.cubes.iter().enumerate() {
        let kind = if *cube { "cube" } else { "2d" };
        let _ = writeln!(
            text,
            "@group(3) @binding({}) var p_picture{k}: texture_{kind}<f32>;",
            k + 2
        );
    }
    for k in 0..needs.samplers {
        let at = needs.cubes.len() + 2 + k;
        let _ = writeln!(text, "@group(3) @binding({at}) var p_mix{k}: sampler;");
    }
    let around = include_str!("painted.wgsl");
    let (before, after) = around.split_once("//@program").ok_or("no program")?;
    text.push_str(before);
    text.push_str(&body);
    text.push_str(after);
    Ok((text, needs))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line of each kind that the extractor writes.
    const ALL: &str = "uint4 r0 = 0;
uint4 r1 = 0;
uint4 r2 = 0;
r0.xyzw = asuint(tp0.Sample(sp0, asfloat(asuint(q.uv01).xy)).xyzw);
r1.xy = asuint(asfloat(asuint(q.uv23).zw) * asfloat(asuint(m[3]).xx) + (-asfloat(r0.yz)));
r1.zw = asuint(saturate(abs(asfloat(r0.xy)) + asfloat((0x3f800000u).xx)));
r2.x = (asfloat(r1.x) >= asfloat(0u)) ? (0xffffffffu).x : (0u).x;
r2.yz = (asint(r1.xy) != asint(uint2(1u, 0x80000000u))) ? (0xffffffffu).xx : (0u).xx;
r2.xyz = asuint((r2.xyz != 0) ? asfloat(r0.xyz) : asfloat(r1.xxx));
r0.w = r2.x & 0x3f800000u;
r0.w = ~r0.w;
r0.z = asuint((-asfloat(0xbf000000u)) * asfloat(r0.w));
r1.xyz = asuint(dot(asfloat(asuint(q.normal).xyz), asfloat(uint3(0x3e99999au, 1058474557u, 0x3de147aeu))).xxx);
r1.x = asuint(tp1.SampleBias(s2, asfloat(r1.xy), asfloat(asuint(view[4]).x)).w);
r1.y = asuint(cp2.SampleLevel(sp1, asfloat(r1.xyz), asfloat(0x40000000u)).x);
r1.z = asuint(tTo.SampleGrad(s2, asfloat(r1.xy), asfloat(r0.xy), (-asfloat(r0.zw))).x);
{ float4 w = 0; w.xy = asfloat(r1.xy);
r0.xy = asuint(sin(w.xy));
r2.x = asuint(cos(w.x));
}
if (r0.x != 0) {
r0.x = asuint(rcp(asfloat(r0.y)));
} else {
r0.x = r0.y << 3u;
if (q.front.xxxx.x == 0) gone = true;
}
r0.yz = asuint((float2)asint(r1.yz));
r0.y = asuint((uint)asfloat(r1.y));
r0.z = asuint(max(asint(r1.y), (-asint(r1.z))) + asint(r0.x));
r0.w = asuint(ddx(asfloat(asuint(q.at).x)) / rsqrt(asfloat(0x7f800000u)));
o0.xyz = asuint(asfloat(r0.xyz) * asfloat(asuint(baked[4]).xyz) + asfloat(asuint(place[5]).xyz));
o0.w = asuint(min(asfloat(asuint(sunlight[1]).w), asfloat(0xbf800000u)));
";

    #[test]
    fn every_kind_of_line_becomes_a_shader() {
        let (text, needs) = shader(ALL).unwrap();
        assert_eq!(needs.cubes, [false, false, true]);
        assert_eq!(needs.samplers, 2);
        let m = naga::front::wgsl::parse_str(&text)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
        let all = naga::valid::Capabilities::all();
        let r = naga::valid::Validator::new(Default::default(), all).validate(&m);
        r.unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    }

    #[test]
    fn what_binds_stronger_goes_first() {
        let (t, _) = wgsl("r0.x = r1.x | r2.x & 1u << 2u;").unwrap();
        assert_eq!(t, "r0.x = (r1.x | (r2.x & (1u << (2u & 31u))));\n");
    }

    #[test]
    fn what_is_not_known_is_refused() {
        for bad in [
            "r0.x = evil(r1.x);",
            "m[3].x = 1u;",
            "if (r0.x != 0) {",
            "}",
            "r0.xy = r1.xyz;",
            "r0.x = asfloat(r1.x);",
            "r0.x = tp99.Sample(s2, asfloat(r0.xy)).x;",
            "r0.x = $;",
        ] {
            assert!(wgsl(bad).is_err(), "{bad}");
        }
    }
}

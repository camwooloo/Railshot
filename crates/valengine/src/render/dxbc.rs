//! The material programs of the game are compiled for Direct3D 11. This reads them, on the computer of whoever has the game installed,
//! and writes them again as WGSL, which runs on Vulkan and on Direct3D 12. Every value is kept as its bits, as the original does, and
//! only seen as a number where an instruction needs one.
use std::collections::BTreeMap;
use std::fmt::Write;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A list of four numbers each.
    List,
    Flat,
    /// An image with several points in each pixel. It is read as a usual one.
    Points,
    Solid,
    Cube,
    Layers,
}

/// What kind of values a texture or a corner has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Float,
    Int,
    Uint,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Float => "f32",
            Kind::Int => "i32",
            Kind::Uint => "u32",
        }
    }
}

/// How a value goes from the corners to the points of a triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Between {
    Flat,
    Smooth,
    /// Straight on the screen.
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resource {
    pub at: usize,
    pub shape: Shape,
    pub kind: Kind,
}

/// One entry of what comes in or goes out.
#[derive(Clone, Debug)]
struct Signature {
    name: String,
    index: u32,
    kind: Kind,
    register: u32,
    mask: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum File {
    Temp,
    Input,
    Output,
    Indexable,
    Immediate,
    Sampler,
    Resource,
    Constants,
    Inline,
    Depth,
    Null,
    Other(u32),
}

#[derive(Clone, Debug)]
struct Place {
    fixed: u32,
    moving: Option<Box<Operand>>,
}

#[derive(Clone, Debug)]
struct Operand {
    file: File,
    /// For what is written.
    mask: u8,
    swizzle: [u8; 4],
    at: Vec<Place>,
    value: [u32; 4],
    negative: bool,
    absolute: bool,
}

#[derive(Clone, Debug)]
struct Instruction {
    op: u32,
    control: u32,
    offset: [i32; 3],
    with: Vec<Operand>,
}

/// Which system value an input or an output is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    Position,
    Corner,
    Copy,
    Front,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub pixel: bool,
    pub resources: Vec<Resource>,
    pub samplers: Vec<usize>,
    /// Number and lines of each block of constants.
    pub blocks: Vec<(usize, usize)>,
    inputs: Vec<Signature>,
    outputs: Vec<Signature>,
    systems: Vec<(u32, System)>,
    between: BTreeMap<u32, Between>,
    position_out: Option<u32>,
    temps: u32,
    indexable: Vec<(u32, u32)>,
    inline: Vec<[u32; 4]>,
    body: Vec<Instruction>,
}

/// Where the shader finds its things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Binding {
    pub group: u32,
    pub binding: u32,
}

/// A block of constants: some lines of a list of numbers, which can hold several blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Block {
    pub at: Binding,
    pub from: usize,
    /// What a program reads beyond them is zero.
    pub lines: usize,
    /// Of the whole list.
    pub all: usize,
}

/// What the other side of a texture is, where it is not a usual one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Source {
    #[default]
    Usual,
    /// The depth of the world: read point by point.
    Depth,
    /// The mask of who drew each point: it stands in the second number, as in the original.
    Mask,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bindings {
    /// One that is missing here is all zero.
    pub blocks: BTreeMap<usize, Block>,
    pub textures: BTreeMap<usize, (Binding, Source)>,
    pub samplers: BTreeMap<usize, Binding>,
}

struct Words<'a> {
    all: &'a [u32],
    at: usize,
}

impl Words<'_> {
    fn next(&mut self) -> Result<u32> {
        let v = self
            .all
            .get(self.at)
            .copied()
            .ok_or("material program cut short")?;
        self.at += 1;
        Ok(v)
    }
}

fn word(b: &[u8], at: usize) -> Result<u32> {
    let w = b.get(at..at + 4).ok_or("material program cut short")?;
    Ok(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
}

fn signature(b: &[u8], tag: &[u8]) -> Result<Vec<Signature>> {
    let (size, skip) = match tag {
        b"ISG1" | b"OSG1" => (32, 4),
        b"OSG5" => (28, 4),
        _ => (24, 0),
    };
    let mut all = Vec::new();
    for k in 0..word(b, 0)?.min(64) as usize {
        let e = 8 + k * size + skip;
        let name = word(b, e)? as usize;
        let text = b.get(name..).ok_or("bad signature")?;
        let end = text.iter().position(|c| *c == 0).ok_or("bad signature")?;
        all.push(Signature {
            name: String::from_utf8_lossy(&text[..end]).to_ascii_uppercase(),
            index: word(b, e + 4)?,
            kind: match word(b, e + 12)? {
                1 => Kind::Uint,
                2 => Kind::Int,
                _ => Kind::Float,
            },
            register: word(b, e + 16)?,
            mask: word(b, e + 20)? as u8,
        });
    }
    Ok(all)
}

fn operand(w: &mut Words) -> Result<Operand> {
    let t = w.next()?;
    let (mut negative, mut absolute) = (false, false);
    let mut more = t >> 31 != 0;
    while more {
        let e = w.next()?;
        if e & 63 == 1 {
            let m = e >> 6 & 255;
            negative = m & 1 != 0;
            absolute = m & 2 != 0;
        }
        more = e >> 31 != 0;
    }
    let count = t & 3;
    let pick = t >> 4 & 255;
    let (mut mask, mut swizzle) = (15, [0, 1, 2, 3]);
    match (count, t >> 2 & 3) {
        (2, 0) => mask = (pick & 15) as u8,
        (2, 1) => swizzle = std::array::from_fn(|k| (pick >> (k * 2) & 3) as u8),
        (2, 2) => {
            swizzle = [(pick & 3) as u8; 4];
        }
        (1, _) => {
            swizzle = [0; 4];
            mask = 1;
        }
        _ => {}
    }
    let file = match t >> 12 & 255 {
        0 => File::Temp,
        1 => File::Input,
        2 => File::Output,
        3 => File::Indexable,
        4 => File::Immediate,
        6 => File::Sampler,
        7 => File::Resource,
        8 => File::Constants,
        9 => File::Inline,
        12 | 38 | 39 => File::Depth,
        13 => File::Null,
        k => File::Other(k),
    };
    let mut value = [0; 4];
    if file == File::Immediate {
        if count == 2 {
            for v in &mut value {
                *v = w.next()?;
            }
        } else {
            value = [w.next()?; 4];
        }
    }
    let mut at = Vec::new();
    for k in 0..(t >> 20 & 3) {
        let how = t >> (22 + k * 3) & 7;
        let fixed = match how {
            0 | 3 => w.next()?,
            1 | 4 => {
                w.next()?;
                w.next()?
            }
            _ => 0,
        };
        let moving = if how >= 2 {
            Some(Box::new(operand(w)?))
        } else {
            None
        };
        at.push(Place { fixed, moving });
    }
    Ok(Operand {
        file,
        mask,
        swizzle,
        at,
        value,
        negative,
        absolute,
    })
}

impl Program {
    pub fn read(code: &[u8]) -> Result<Self> {
        if code.len() < 32 || &code[..4] != b"DXBC" {
            return Err("not a material program".into());
        }
        let mut p = Program {
            pixel: false,
            resources: Vec::new(),
            samplers: Vec::new(),
            blocks: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            systems: Vec::new(),
            between: BTreeMap::new(),
            position_out: None,
            temps: 0,
            indexable: Vec::new(),
            inline: Vec::new(),
            body: Vec::new(),
        };
        let mut words = Vec::new();
        for k in 0..word(code, 28)?.min(32) as usize {
            let at = word(code, 32 + k * 4)? as usize;
            let size = word(code, at + 4)? as usize;
            let b = code
                .get(at + 8..at + 8 + size)
                .ok_or("bad part of a material program")?;
            match &code[at..at + 4] {
                t @ (b"ISGN" | b"ISG1") => p.inputs = signature(b, t)?,
                t @ (b"OSGN" | b"OSG5" | b"OSG1") => p.outputs = signature(b, t)?,
                b"SHEX" | b"SHDR" => {
                    words = b
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|w| u32::from_le_bytes(*w))
                        .collect();
                }
                _ => {}
            }
        }
        let mut w = Words { all: &words, at: 0 };
        p.pixel = match w.next()? >> 16 {
            0 => true,
            1 => false,
            _ => return Err("only programs of corners and of points are known".into()),
        };
        let length = (w.next()? as usize).min(words.len());
        w.all = &words[..length];
        while w.at < length {
            let start = w.at;
            let t = w.next()?;
            let op = t & 2047;
            if op == 53 {
                let n = w.next()? as usize;
                if n < 2 || start + n > length {
                    return Err("bad data in a material program".into());
                }
                if t >> 11 == 3 {
                    p.inline = words[start + 2..start + n].as_chunks::<4>().0.to_vec();
                }
                w.at = start + n;
                continue;
            }
            let end = start + (t >> 24 & 127) as usize;
            if end <= start || end > length {
                return Err("bad instruction in a material program".into());
            }
            let mut offset = [0; 3];
            let mut more = t >> 31 != 0;
            while more {
                let e = w.next()?;
                if e & 63 == 1 {
                    offset = std::array::from_fn(|k| (e << (19 - k * 4)) as i32 >> 28);
                }
                more = e >> 31 != 0;
            }
            let mut inner = Words {
                all: &words[..end],
                at: w.at,
            };
            p.instruction(op, t, offset, &mut inner)?;
            w.at = end;
        }
        Ok(p)
    }

    fn instruction(&mut self, op: u32, t: u32, offset: [i32; 3], w: &mut Words) -> Result<()> {
        match op {
            // blocks of constants, textures, samplers
            88 => {
                let o = operand(w)?;
                let kind = match w.next()? & 15 {
                    3 => Kind::Int,
                    4 => Kind::Uint,
                    _ => Kind::Float,
                };
                let shape = match t >> 11 & 31 {
                    1 => Shape::List,
                    3 => Shape::Flat,
                    4 => Shape::Points,
                    5 => Shape::Solid,
                    6 => Shape::Cube,
                    8 => Shape::Layers,
                    k => return Err(format!("texture of a kind that is not known: {k}")),
                };
                let at = o.at.first().ok_or("bad texture")?.fixed as usize;
                self.resources.push(Resource { at, shape, kind });
            }
            89 => {
                let o = operand(w)?;
                let [at, lines] = &o.at[..] else {
                    return Err("bad constants".into());
                };
                self.blocks.push((at.fixed as usize, lines.fixed as usize));
            }
            90 => self
                .samplers
                .push(operand(w)?.at.first().ok_or("bad sampler")?.fixed as usize),
            // what comes in
            96 | 97 | 99 | 100 => {
                let o = operand(w)?;
                let register = o.at.first().ok_or("bad input")?.fixed;
                match w.next()? & 65535 {
                    1 => self.systems.push((register, System::Position)),
                    6 => self.systems.push((register, System::Corner)),
                    8 => self.systems.push((register, System::Copy)),
                    9 => self.systems.push((register, System::Front)),
                    _ => {}
                }
            }
            98 => {
                let register = operand(w)?.at.first().ok_or("bad input")?.fixed;
                let how = match t >> 11 & 15 {
                    1 => Between::Flat,
                    4 | 5 | 7 => Between::Screen,
                    _ => Between::Smooth,
                };
                self.between.insert(register, how);
            }
            103 => {
                let register = operand(w)?.at.first().ok_or("bad output")?.fixed;
                if w.next()? & 65535 == 1 {
                    self.position_out = Some(register);
                }
            }
            104 => self.temps = w.next()?.min(4096),
            105 => {
                let (n, size) = (w.next()?, w.next()?);
                self.indexable.push((n, size.clamp(1, 4096)));
            }
            91 | 95 | 101 | 102 | 106 | 58 => {}
            _ => {
                let mut with = Vec::new();
                while w.at < w.all.len() {
                    with.push(operand(w)?);
                }
                self.body.push(Instruction {
                    op,
                    control: t,
                    offset,
                    with,
                });
            }
        }
        Ok(())
    }

    /// What comes from the buffers, and not from the card itself, which is only declared where it is used.
    fn corners(&self) -> impl Iterator<Item = &Signature> {
        let system = |r| self.systems.iter().any(|s| s.0 == r);
        let own = move |s: &&Signature| !system(s.register) && !s.name.starts_with("SV_");
        self.inputs.iter().filter(own)
    }

    /// Which corners' values are needed: the number behind the name and how the values stand there.
    pub fn attributes(&self) -> Vec<(u32, Kind)> {
        let all = self.corners().filter(|_| !self.pixel);
        all.map(|s| (s.index, s.kind)).collect()
    }

    /// Of a program of points: what it takes from the corners.
    pub fn takes(&self) -> BTreeMap<u32, Between> {
        let system = |r| self.systems.iter().any(|s| s.0 == r);
        self.between
            .iter()
            .filter(|(r, _)| !system(**r))
            .map(|(r, b)| (*r, *b))
            .collect()
    }

    /// A program of corners that puts a drawing in the middle of the screen, for this program of points. Each one expects its data in its
    /// own order, so it is assembled for it. The size comes as the corner's value 0: half of the screen is 1.
    pub fn on_screen(&self) -> String {
        let (mut fields, mut sets) = (String::new(), String::new());
        for (r, b) in self.takes() {
            let value =
                self.inputs
                    .iter()
                    .find(|s| s.register == r)
                    .map_or("vec4(0f)", |s| match (&s.name[..], s.index) {
                        ("COLOR", _) => "vec4(1f)",
                        ("TEXCOORD", 0..4) => "vec4(uv, uv)",
                        ("TEXCOORD", 7) => "vec4(0f, 0f, 0f, 1f)",
                        ("TEXCOORD", 10) => "vec4(1f, 0f, 0f, 0f)",
                        ("TEXCOORD", 11) => "vec4(0f, 0f, 1f, 1f)",
                        ("TEXCOORD", _) => "p",
                        _ => "vec4(0f)",
                    });
            let _ = match b {
                Between::Flat => {
                    let _ = writeln!(sets, "    o.o{r} = bitcast<vec4<u32>>({value});");
                    writeln!(
                        fields,
                        "    @location({r}) @interpolate(flat) o{r}: vec4<u32>,"
                    )
                }
                _ => {
                    let _ = writeln!(sets, "    o.o{r} = {value};");
                    let how = if b == Between::Screen {
                        " @interpolate(linear)"
                    } else {
                        ""
                    };
                    writeln!(fields, "    @location({r}){how} o{r}: vec4<f32>,")
                }
            };
        }
        format!(
            "struct Out {{
    @builtin(position) place: vec4<f32>,
{fields}}}

@vertex fn main(@builtin(vertex_index) i: u32, @location(0) t: vec4<f32>) -> Out {{
    let uv = vec2(f32(i & 1u), f32(i >> 1u));
    let p = vec4((uv.x * 2f - 1f) * t.x, (1f - uv.y * 2f) * t.y, 1f, 1f);
    var o: Out;
    o.place = p;
{sets}    return o;
}}
"
        )
    }

    /// `between`: what the program of points takes. Both sides have to say the same.
    pub fn wgsl(&self, bindings: &Bindings, between: &BTreeMap<u32, Between>) -> Result<String> {
        let mut o = Writer {
            p: self,
            bindings,
            text: String::new(),
            deep: 1,
            next: 0,
            switches: Vec::new(),
        };
        o.declare()?;
        o.body()?;
        o.entry(between)?;
        Ok(o.text)
    }
}

struct Writer<'a> {
    p: &'a Program,
    bindings: &'a Bindings,
    text: String,
    deep: usize,
    /// For names that are used once.
    next: u32,
    /// Of each open switch: the values that wait for their part, and whether the usual case was there.
    switches: Vec<Switch>,
}

struct Switch {
    waiting: Vec<String>,
    usual: bool,
    open: bool,
}

const XYZW: [char; 4] = ['x', 'y', 'z', 'w'];

fn kind_of(kind: Kind, n: usize) -> String {
    if n == 1 {
        kind.name().into()
    } else {
        format!("vec{n}<{}>", kind.name())
    }
}

fn float(bits: u32) -> String {
    let f = f32::from_bits(bits);
    if f.is_finite() {
        format!("{f:?}f")
    } else {
        // a shader can't name these, but it can make them
        format!("bitcast<f32>(bits({bits}u))")
    }
}

macro_rules! line {
    ($o:expr, $($a:tt)*) => {{
        for _ in 0..$o.deep {
            $o.text.push_str("    ");
        }
        let _ = writeln!($o.text, $($a)*);
    }};
}

impl Writer<'_> {
    fn declare(&mut self) -> Result<()> {
        let p = self.p;
        self.text.push_str("fn bits(x: u32) -> u32 { return x; }\n");
        let mut lists = BTreeMap::new();
        for b in p
            .blocks
            .iter()
            .filter_map(|(at, _)| self.bindings.blocks.get(at))
        {
            lists.insert((b.at.group, b.at.binding), b.all.max(1));
        }
        for ((group, binding), all) in lists {
            let _ = writeln!(
                self.text,
                "@group({group}) @binding({binding}) var<uniform> c{group}_{binding}: array<vec4<u32>, {all}>;"
            );
        }
        for r in &p.resources {
            let &(b, source) = self
                .bindings
                .textures
                .get(&r.at)
                .ok_or("texture without a place")?;
            let k = r.kind.name();
            let (space, of) = match (source, r.shape) {
                (Source::Depth, _) => ("", "texture_depth_2d".into()),
                (Source::Mask, _) => ("", "texture_2d<u32>".into()),
                (_, Shape::List) => ("<storage, read>", "array<vec4<u32>>".into()),
                (_, Shape::Flat | Shape::Points) => ("", format!("texture_2d<{k}>")),
                (_, Shape::Solid) => ("", format!("texture_3d<{k}>")),
                (_, Shape::Cube) => ("", format!("texture_cube<{k}>")),
                (_, Shape::Layers) => ("", format!("texture_2d_array<{k}>")),
            };
            let _ = writeln!(
                self.text,
                "@group({}) @binding({}) var{space} t{}: {of};",
                b.group, b.binding, r.at
            );
        }
        for s in &p.samplers {
            let b = self
                .bindings
                .samplers
                .get(s)
                .ok_or("sampler without a place")?;
            let _ = writeln!(
                self.text,
                "@group({}) @binding({}) var s{s}: sampler;",
                b.group, b.binding
            );
        }
        for (r, _) in self.registers(&p.inputs) {
            let _ = writeln!(self.text, "var<private> v{r}: vec4<u32>;");
        }
        for (r, _) in self.registers(&p.outputs) {
            let _ = writeln!(self.text, "var<private> o{r}: vec4<u32>;");
        }
        if p.pixel {
            self.text.push_str("var<private> depth: u32;\n");
        }
        if !p.inline.is_empty() {
            let all: Vec<_> = p
                .inline
                .iter()
                .map(|v| format!("vec4<u32>({}u, {}u, {}u, {}u)", v[0], v[1], v[2], v[3]))
                .collect();
            let _ = writeln!(
                self.text,
                "const listed = array<vec4<u32>, {}>({});",
                all.len(),
                all.join(", ")
            );
        }
        Ok(())
    }

    /// Each register once, with all its parts.
    fn registers(&self, of: &[Signature]) -> BTreeMap<u32, u8> {
        let mut r = BTreeMap::new();
        for s in of.iter().filter(|s| s.register != u32::MAX) {
            *r.entry(s.register).or_insert(0) |= s.mask;
        }
        r
    }

    fn body(&mut self) -> Result<()> {
        let p = self.p;
        self.text.push_str("\nfn program() {\n");
        for r in 0..p.temps {
            line!(self, "var r{r}: vec4<u32>;");
        }
        for (x, size) in &p.indexable {
            line!(self, "var x{x}: array<vec4<u32>, {size}>;");
        }
        if !p.inline.is_empty() {
            line!(self, "var fixed = listed;");
        }
        for i in &p.body {
            self.write(i)?;
        }
        self.text.push_str("}\n");
        Ok(())
    }

    /// The place in a list, as a number without sign.
    fn index(&self, p: &Place) -> Result<String> {
        Ok(match &p.moving {
            None => format!("{}u", p.fixed),
            Some(m) => format!("({}u + {})", p.fixed, self.read(m, &[0], Kind::Uint)?),
        })
    }

    /// A register as four times 32 bits.
    fn register(&self, o: &Operand) -> Result<String> {
        let first = |o: &Operand| o.at.first().cloned().ok_or("bad register");
        Ok(match o.file {
            File::Temp | File::Input | File::Output => {
                let p = first(o)?;
                if p.moving.is_some() {
                    return Err("a register found by a number is not known".into());
                }
                let letter = match o.file {
                    File::Temp => 'r',
                    File::Input => 'v',
                    _ => 'o',
                };
                format!("{letter}{}", p.fixed)
            }
            File::Indexable => {
                let [x, p] = &o.at[..] else {
                    return Err("bad register".into());
                };
                format!("x{}[{}]", x.fixed, self.index(p)?)
            }
            File::Inline => {
                let p = first(o)?;
                format!(
                    "fixed[min({}, {}u)]",
                    self.index(&p)?,
                    self.p.inline.len().max(1) - 1
                )
            }
            File::Constants => {
                let [block, p] = &o.at[..] else {
                    return Err("bad constants".into());
                };
                let at = block.fixed as usize;
                let Some(b) = self.bindings.blocks.get(&at).filter(|b| b.lines > 0) else {
                    return Ok("vec4<u32>()".into());
                };
                let name = format!("c{}_{}", b.at.group, b.at.binding);
                if p.moving.is_none() {
                    let line = p.fixed as usize;
                    if line >= b.lines {
                        "vec4<u32>()".into()
                    } else {
                        format!("{name}[{}]", b.from + line)
                    }
                } else {
                    let i = self.index(p)?;
                    let (from, last, lines) = (b.from, b.lines - 1, b.lines);
                    format!(
                        "select(vec4<u32>(), {name}[{from}u + min({i}, {last}u)], {i} < {lines}u)"
                    )
                }
            }
            File::Null => "vec4<u32>()".into(),
            f => return Err(format!("a register that is not known: {f:?}")),
        })
    }

    /// The numbers of an operand that belong to these parts of the result.
    fn read(&self, o: &Operand, parts: &[usize], kind: Kind) -> Result<String> {
        let n = parts.len();
        let mut e = if o.file == File::Immediate {
            let one = |k: usize| {
                let v = o.value[usize::from(o.swizzle[k])];
                match kind {
                    Kind::Float => float(v),
                    Kind::Int => format!("bitcast<i32>({v}u)"),
                    Kind::Uint => format!("{v}u"),
                }
            };
            if n == 1 {
                one(parts[0])
            } else {
                let all: Vec<_> = parts.iter().map(|k| one(*k)).collect();
                format!("{}({})", kind_of(kind, n), all.join(", "))
            }
        } else {
            let pick: String = parts
                .iter()
                .map(|k| XYZW[usize::from(o.swizzle[*k])])
                .collect();
            let r = self.register(o)?;
            let e = if pick == "xyzw" {
                r
            } else {
                format!("{r}.{pick}")
            };
            if kind == Kind::Uint {
                e
            } else {
                format!("bitcast<{}>({e})", kind_of(kind, n))
            }
        };
        if kind == Kind::Uint && (o.negative || o.absolute) {
            // the sign of numbers that are only carried along, or of whole ones: whoever reads says which
            return Err("a sign on bits".into());
        }
        if o.absolute {
            e = format!("abs({e})");
        }
        if o.negative {
            e = format!("(-{e})");
        }
        Ok(e)
    }

    /// Bits that are carried along. A sign means that they are a number.
    fn carry(&self, o: &Operand, parts: &[usize]) -> Result<String> {
        if o.negative || o.absolute {
            let e = self.read(o, parts, Kind::Float)?;
            return Ok(format!(
                "bitcast<{}>({e})",
                kind_of(Kind::Uint, parts.len())
            ));
        }
        self.read(o, parts, Kind::Uint)
    }

    fn parts(o: &Operand) -> Vec<usize> {
        (0..4).filter(|k| o.mask >> k & 1 != 0).collect()
    }

    /// Puts bits, as many as the parts, where they belong.
    fn keep(&mut self, to: &Operand, bits: &str) -> Result<()> {
        if to.file == File::Null {
            return Ok(());
        }
        if to.file == File::Depth {
            line!(self, "depth = {bits};");
            return Ok(());
        }
        let (r, parts) = (self.register(to)?, Self::parts(to));
        match parts[..] {
            [_, _, _, _] => line!(self, "{r} = {bits};"),
            [k] => line!(self, "{r}.{} = {bits};", XYZW[k]),
            _ => {
                let t = self.name();
                line!(self, "let {t} = {bits};");
                for (i, k) in parts.iter().enumerate() {
                    line!(self, "{r}.{} = {t}.{};", XYZW[*k], XYZW[i]);
                }
            }
        }
        Ok(())
    }

    fn name(&mut self) -> String {
        self.next += 1;
        format!("k{}", self.next)
    }

    /// A number, cut to 0 and 1 where the instruction says so.
    fn keep_float(&mut self, i: &Instruction, to: &Operand, e: &str) -> Result<()> {
        let n = Self::parts(to).len();
        let e = if i.control >> 13 & 1 != 0 {
            format!("saturate({e})")
        } else {
            e.into()
        };
        self.keep(to, &format!("bitcast<{}>({e})", kind_of(Kind::Uint, n)))
    }

    fn condition(&self, i: &Instruction) -> Result<String> {
        let c = self.carry(i.with.first().ok_or("bad condition")?, &[0])?;
        Ok(format!(
            "{c} {} 0u",
            if i.control >> 18 & 1 != 0 { "!=" } else { "==" }
        ))
    }

    fn close_case(&mut self) {
        if let Some(s) = self.switches.last_mut()
            && s.open
        {
            s.open = false;
            self.deep -= 1;
            line!(self, "}}");
        }
    }

    /// The values that were said before the first instruction of their part.
    fn open_case(&mut self) {
        let Some(s) = self.switches.last_mut() else {
            return;
        };
        if s.open || s.waiting.is_empty() {
            return;
        }
        s.open = true;
        let all = s.waiting.join(", ");
        s.waiting.clear();
        line!(self, "case {all}: {{");
        self.deep += 1;
    }

    fn write(&mut self, i: &Instruction) -> Result<()> {
        use Kind::{Float as F, Int as I, Uint as U};
        if !matches!(i.op, 6 | 10 | 23) {
            self.open_case();
        }
        let w = &i.with;
        let need = |n: usize| {
            if w.len() < n {
                Err(format!("instruction {} is cut short", i.op))
            } else {
                Ok(())
            }
        };
        // flow first: it has no result
        match i.op {
            2 => {
                // the end of a part of a switch, unless it is inside of something else
                line!(self, "break;");
                return Ok(());
            }
            3 => {
                line!(self, "if {} {{ break; }}", self.condition(i)?);
                return Ok(());
            }
            6 | 10 => {
                self.close_case();
                let value = if i.op == 6 {
                    let o = w.first().ok_or("bad case")?;
                    format!("{}u", o.value[0])
                } else {
                    "default".into()
                };
                let s = self.switches.last_mut().ok_or("a case without a switch")?;
                s.usual |= i.op == 10;
                s.waiting.push(value);
                return Ok(());
            }
            7 => {
                line!(self, "continue;");
                return Ok(());
            }
            8 => {
                line!(self, "if {} {{ continue; }}", self.condition(i)?);
                return Ok(());
            }
            13 => {
                line!(self, "if {} {{ discard; }}", self.condition(i)?);
                return Ok(());
            }
            18 => {
                self.deep -= 1;
                line!(self, "}} else {{");
                self.deep += 1;
                return Ok(());
            }
            21 | 22 => {
                self.deep -= 1;
                line!(self, "}}");
                if i.op == 22 {
                    self.switches.pop();
                }
                return Ok(());
            }
            23 => {
                self.open_case();
                self.close_case();
                let s = self.switches.pop().ok_or("the end of no switch")?;
                if !s.usual {
                    line!(self, "default: {{}}");
                }
                self.deep -= 1;
                line!(self, "}}");
                return Ok(());
            }
            31 => {
                line!(self, "if {} {{", self.condition(i)?);
                self.deep += 1;
                return Ok(());
            }
            48 => {
                line!(self, "loop {{");
                self.deep += 1;
                // what is inside of a loop belongs to no case
                self.switches.push(Switch {
                    waiting: Vec::new(),
                    usual: true,
                    open: false,
                });
                return Ok(());
            }
            62 => {
                line!(self, "return;");
                return Ok(());
            }
            63 => {
                line!(self, "if {} {{ return; }}", self.condition(i)?);
                return Ok(());
            }
            76 => {
                let c = self.carry(w.first().ok_or("bad switch")?, &[0])?;
                line!(self, "switch {c} {{");
                self.deep += 1;
                self.switches.push(Switch {
                    waiting: Vec::new(),
                    usual: false,
                    open: false,
                });
                return Ok(());
            }
            _ => {}
        }
        need(2)?;
        let to = &w[0];
        let parts = Self::parts(to);
        let n = parts.len();
        let bits = kind_of(U, n);
        let same = |e: String| {
            if n == 1 {
                e
            } else {
                format!("{}({e})", kind_of(F, n))
            }
        };
        let float = |o: &Self, k: usize| -> Result<String> {
            o.read(w.get(k).ok_or("cut short")?, &parts, F)
        };
        let int = |o: &Self, k: usize| -> Result<String> {
            o.read(w.get(k).ok_or("cut short")?, &parts, I)
        };
        // the sign of a whole number turns it around
        let uint = |o: &Self, k: usize| -> Result<String> {
            let a = w.get(k).ok_or("cut short")?;
            if a.negative || a.absolute {
                return Ok(format!("bitcast<{bits}>({})", o.read(a, &parts, I)?));
            }
            o.read(a, &parts, U)
        };
        let truth = |c: String| {
            if n == 1 {
                format!("select(0u, 4294967295u, {c})")
            } else {
                format!("select({bits}(), {bits}(4294967295u), {c})")
            }
        };
        let e = match i.op {
            0 => Some(format!("{} + {}", float(self, 1)?, float(self, 2)?)),
            11 | 122 => Some(format!("dpdx({})", float(self, 1)?)),
            12 | 124 => Some(format!("dpdy({})", float(self, 1)?)),
            123 => Some(format!("dpdxFine({})", float(self, 1)?)),
            125 => Some(format!("dpdyFine({})", float(self, 1)?)),
            14 => Some(format!("{} / {}", float(self, 1)?, float(self, 2)?)),
            15..=17 => {
                need(3)?;
                let all = &[0, 1, 2, 3][..i.op as usize - 13];
                Some(same(format!(
                    "dot({}, {})",
                    self.read(&w[1], all, F)?,
                    self.read(&w[2], all, F)?
                )))
            }
            25 => Some(format!("exp2({})", float(self, 1)?)),
            26 => Some(format!("fract({})", float(self, 1)?)),
            43 => Some(format!("{}({})", kind_of(F, n), int(self, 1)?)),
            47 => Some(format!("log2({})", float(self, 1)?)),
            50 => Some(format!(
                "{} * {} + {}",
                float(self, 1)?,
                float(self, 2)?,
                float(self, 3)?
            )),
            51 => Some(format!("min({}, {})", float(self, 1)?, float(self, 2)?)),
            52 => Some(format!("max({}, {})", float(self, 1)?, float(self, 2)?)),
            56 => Some(format!("{} * {}", float(self, 1)?, float(self, 2)?)),
            64 => Some(format!("round({})", float(self, 1)?)),
            65 => Some(format!("floor({})", float(self, 1)?)),
            66 => Some(format!("ceil({})", float(self, 1)?)),
            67 => Some(format!("trunc({})", float(self, 1)?)),
            68 => Some(format!("inverseSqrt({})", float(self, 1)?)),
            75 => Some(format!("sqrt({})", float(self, 1)?)),
            86 => Some(format!("{}({})", kind_of(F, n), uint(self, 1)?)),
            129 => Some(format!("1f / {}", float(self, 1)?)),
            54 if i.control >> 13 & 1 != 0 => Some(float(self, 1)?),
            55 if i.control >> 13 & 1 != 0 => {
                need(4)?;
                let c = self.carry(&w[1], &parts)?;
                let zero = if n == 1 {
                    "0u".to_string()
                } else {
                    format!("{bits}()")
                };
                Some(format!(
                    "select({}, {}, {c} != {zero})",
                    float(self, 3)?,
                    float(self, 2)?
                ))
            }
            131 => {
                let a = &w[1];
                let one: Result<Vec<_>> = parts
                    .iter()
                    .map(|k| Ok(format!("unpack2x16float({}).x", self.read(a, &[*k], U)?)))
                    .collect();
                let one = one?.join(", ");
                Some(if n == 1 {
                    one
                } else {
                    format!("{}({one})", kind_of(F, n))
                })
            }
            45 | 46 | 69..=74 | 108 | 109 | 61 => Some(self.texture(i, &parts)?),
            _ => None,
        };
        if let Some(e) = e {
            return self.keep_float(i, to, &e);
        }
        let each = |o: &Self, f: &str, rest: &str| -> Result<String> {
            let one: Result<Vec<_>> = parts
                .iter()
                .map(|k| Ok(format!("{f}({}{rest})", o.read(&w[1], &[*k], F)?)))
                .collect();
            let one = one?.join(", ");
            Ok(if n == 1 {
                one
            } else {
                format!("{bits}({one})")
            })
        };
        let of_int = |e: String| format!("bitcast<{bits}>({e})");
        let low = if n == 1 {
            "31u".to_string()
        } else {
            format!("{bits}(31u)")
        };
        let e = match i.op {
            1 => format!("{} & {}", uint(self, 1)?, uint(self, 2)?),
            24 => truth(format!("{} == {}", float(self, 1)?, float(self, 2)?)),
            27 => of_int(format!("{}({})", kind_of(I, n), float(self, 1)?)),
            28 => format!("{bits}({})", float(self, 1)?),
            29 => truth(format!("{} >= {}", float(self, 1)?, float(self, 2)?)),
            30 => format!("{} + {}", uint(self, 1)?, uint(self, 2)?),
            32 => truth(format!("{} == {}", uint(self, 1)?, uint(self, 2)?)),
            33 => truth(format!("{} >= {}", int(self, 1)?, int(self, 2)?)),
            34 => truth(format!("{} < {}", int(self, 1)?, int(self, 2)?)),
            35 | 82 => format!(
                "{} * {} + {}",
                uint(self, 1)?,
                uint(self, 2)?,
                uint(self, 3)?
            ),
            36 => of_int(format!("max({}, {})", int(self, 1)?, int(self, 2)?)),
            37 => of_int(format!("min({}, {})", int(self, 1)?, int(self, 2)?)),
            39 => truth(format!("{} != {}", uint(self, 1)?, uint(self, 2)?)),
            40 => of_int(format!("-({})", int(self, 1)?)),
            41 => format!("{} << ({} & {low})", uint(self, 1)?, uint(self, 2)?),
            42 => of_int(format!("{} >> ({} & {low})", int(self, 1)?, uint(self, 2)?)),
            49 => truth(format!("{} < {}", float(self, 1)?, float(self, 2)?)),
            54 => self.carry(&w[1], &parts)?,
            55 => {
                need(4)?;
                let (c, a, b) = (
                    self.carry(&w[1], &parts)?,
                    self.carry(&w[2], &parts)?,
                    self.carry(&w[3], &parts)?,
                );
                let zero = if n == 1 {
                    "0u".to_string()
                } else {
                    format!("{bits}()")
                };
                format!("select({b}, {a}, {c} != {zero})")
            }
            57 => truth(format!("{} != {}", float(self, 1)?, float(self, 2)?)),
            59 => format!("~({})", uint(self, 1)?),
            60 => format!("{} | {}", uint(self, 1)?, uint(self, 2)?),
            79 => truth(format!("{} < {}", uint(self, 1)?, uint(self, 2)?)),
            80 => truth(format!("{} >= {}", uint(self, 1)?, uint(self, 2)?)),
            83 => format!("max({}, {})", uint(self, 1)?, uint(self, 2)?),
            84 => format!("min({}, {})", uint(self, 1)?, uint(self, 2)?),
            85 => format!("{} >> ({} & {low})", uint(self, 1)?, uint(self, 2)?),
            87 => format!("{} ^ {}", uint(self, 1)?, uint(self, 2)?),
            130 => each(self, "pack2x16float(vec2<f32>", ", 0f)")?,
            134 => format!("countOneBits({})", uint(self, 1)?),
            135 | 136 | 137 | 141 => {
                let f = match i.op {
                    136 => "firstTrailingBit",
                    141 => "reverseBits",
                    _ => "firstLeadingBit",
                };
                match i.op {
                    // counted from the other end
                    135 => {
                        let t = self.name();
                        line!(self, "let {t} = {f}({});", uint(self, 1)?);
                        format!("select({bits}(31u) - {t}, {t}, {t} == {bits}(4294967295u))")
                    }
                    137 => {
                        let t = self.name();
                        line!(self, "let {t} = bitcast<{bits}>({f}({}));", int(self, 1)?);
                        format!("select({bits}(31u) - {t}, {t}, {t} == {bits}(4294967295u))")
                    }
                    _ => format!("{f}({})", uint(self, 1)?),
                }
            }
            138 | 139 => {
                need(4)?;
                let one: Result<Vec<_>> = parts
                    .iter()
                    .map(|k| {
                        let k = &[*k];
                        let value = self.read(&w[3], k, if i.op == 138 { U } else { I })?;
                        let e = format!(
                            "extractBits({value}, {} & 31u, {} & 31u)",
                            self.read(&w[2], k, U)?,
                            self.read(&w[1], k, U)?
                        );
                        Ok(if i.op == 138 {
                            e
                        } else {
                            format!("bitcast<u32>({e})")
                        })
                    })
                    .collect();
                let one = one?.join(", ");
                if n == 1 {
                    one
                } else {
                    format!("{bits}({one})")
                }
            }
            140 => {
                need(5)?;
                let one: Result<Vec<_>> = parts
                    .iter()
                    .map(|k| {
                        let k = &[*k];
                        Ok(format!(
                            "insertBits({}, {}, {} & 31u, {} & 31u)",
                            self.read(&w[4], k, U)?,
                            self.read(&w[3], k, U)?,
                            self.read(&w[2], k, U)?,
                            self.read(&w[1], k, U)?
                        ))
                    })
                    .collect();
                let one = one?.join(", ");
                if n == 1 {
                    one
                } else {
                    format!("{bits}({one})")
                }
            }
            38 | 77 | 78 | 81 | 142 => return self.two(i),
            k => return Err(format!("an instruction that is not known: {k}")),
        };
        self.keep(to, &e)
    }

    /// Instructions with two results. Both are worked out before one is kept: they may write what they read.
    fn two(&mut self, i: &Instruction) -> Result<()> {
        use Kind::{Float as F, Int as I, Uint as U};
        let w = &i.with;
        if w.len() < 3 {
            return Err("an instruction with two results is cut short".into());
        }
        let mut made = Vec::new();
        for (k, to) in w[..2].iter().enumerate() {
            if to.file == File::Null {
                continue;
            }
            let parts = Self::parts(to);
            let bits = kind_of(U, parts.len());
            let get = |o: &Self, k: usize, kind| -> Result<String> {
                o.read(w.get(k).ok_or("cut short")?, &parts, kind)
            };
            let e = match (i.op, k) {
                (77, _) => {
                    let e = format!("{}({})", ["sin", "cos"][k], get(self, 2, F)?);
                    let e = if i.control >> 13 & 1 != 0 {
                        format!("saturate({e})")
                    } else {
                        e
                    };
                    format!("bitcast<{bits}>({e})")
                }
                (78, _) => {
                    let (a, b) = (get(self, 2, U)?, get(self, 3, U)?);
                    let op = ["/", "%"][k];
                    let all = if parts.len() == 1 {
                        "4294967295u".into()
                    } else {
                        format!("{bits}(4294967295u)")
                    };
                    let one = if parts.len() == 1 {
                        "1u".into()
                    } else {
                        format!("{bits}(1u)")
                    };
                    format!("select({a} {op} max({b}, {one}), {all}, {b} < {one})")
                }
                // only the low half of a product is used by these programs
                (38, 1) => {
                    format!(
                        "bitcast<{bits}>({} * {})",
                        get(self, 2, I)?,
                        get(self, 3, I)?
                    )
                }
                (81, 1) => format!("{} * {}", get(self, 2, U)?, get(self, 3, U)?),
                (142, _) => {
                    let c = self.carry(&w[2], &parts)?;
                    let (a, b) = (
                        self.carry(w.get(3).ok_or("cut short")?, &parts)?,
                        self.carry(w.get(4).ok_or("cut short")?, &parts)?,
                    );
                    let zero = if parts.len() == 1 {
                        "0u".into()
                    } else {
                        format!("{bits}()")
                    };
                    if k == 0 {
                        format!("select({a}, {b}, {c} != {zero})")
                    } else {
                        format!("select({b}, {a}, {c} != {zero})")
                    }
                }
                _ => return Err("the high half of a product is not known".into()),
            };
            let t = self.name();
            line!(self, "let {t} = {e};");
            made.push((to.clone(), t));
        }
        for (to, t) in made {
            self.keep(&to, &t)?;
        }
        Ok(())
    }

    fn texture(&mut self, i: &Instruction, parts: &[usize]) -> Result<String> {
        use Kind::{Float as F, Int as I};
        let w = &i.with;
        let resource = |k: usize| -> Result<(&Operand, Resource, Source)> {
            let o = w.get(k).ok_or("a texture is missing")?;
            let at = o.at.first().ok_or("bad texture")?.fixed as usize;
            let r = self
                .p
                .resources
                .iter()
                .find(|r| r.at == at)
                .ok_or("a texture that was not announced")?;
            let source = self
                .bindings
                .textures
                .get(&at)
                .ok_or("texture without a place")?
                .1;
            Ok((o, *r, source))
        };
        let pick = |o: &Operand| -> String {
            parts
                .iter()
                .map(|k| XYZW[usize::from(o.swizzle[*k])])
                .collect()
        };
        let n = parts.len();
        if i.op == 61 {
            let (o, r, _) = resource(2)?;
            let t = format!("t{}", r.at);
            let mip = self.read(&w[1], &[0], I)?;
            let sizes = match r.shape {
                Shape::List => return Err("the size of a list is not known".into()),
                Shape::Solid => format!("vec3<f32>(textureDimensions({t}, {mip}))"),
                Shape::Layers => {
                    format!(
                        "vec3<f32>(vec2<f32>(textureDimensions({t}, {mip})), f32(textureNumLayers({t})))"
                    )
                }
                _ => format!("vec3<f32>(vec2<f32>(textureDimensions({t}, {mip})), 0f)"),
            };
            let all = format!("vec4<f32>({sizes}, f32(textureNumLevels({t})))");
            let p = pick(o);
            return Ok(match i.control >> 11 & 3 {
                0 => format!("{all}.{p}"),
                1 => format!("vec4<f32>(1f / {sizes}, f32(textureNumLevels({t}))).{p}"),
                _ => format!("bitcast<{}>(vec4<u32>({all}).{p})", kind_of(F, n)),
            });
        }
        let (o, r, source) = resource(2)?;
        let (t, p) = (format!("t{}", r.at), pick(o));
        if matches!(i.op, 45 | 46) {
            if r.shape == Shape::List {
                let at = self.read(&w[1], &[0], Kind::Uint)?;
                let e = format!(
                    "select(vec4<u32>(), {t}[min({at}, arrayLength(&{t}) - 1u)], {at} < arrayLength(&{t}))"
                );
                return Ok(format!("bitcast<{}>({e}.{p})", kind_of(F, n)));
            }
            let solid = r.shape == Shape::Solid;
            let at = self.read(&w[1], if solid { &[0, 1, 2] } else { &[0, 1] }, I)?;
            let [x, y, z] = i.offset;
            let at = match (i.offset, solid) {
                ([0, 0, 0], _) => at,
                (_, true) => format!("{at} + vec3<i32>({x}, {y}, {z})"),
                _ => format!("{at} + vec2<i32>({x}, {y})"),
            };
            let mip = if r.shape == Shape::Points {
                "0".into()
            } else {
                self.read(
                    &w[1],
                    &[if r.shape == Shape::Cube {
                        2
                    } else {
                        2 + usize::from(solid)
                    }],
                    I,
                )?
            };
            return Ok(match (source, r.shape) {
                (Source::Mask, _) => {
                    format!(
                        "bitcast<{}>(vec4<u32>(0u, textureLoad({t}, {at}, 0).x, 0u, 0u).{p})",
                        kind_of(F, n)
                    )
                }
                (Source::Depth, _) => {
                    format!("vec4<f32>(textureLoad({t}, {at}, 0), 0f, 0f, 1f).{p}")
                }
                (_, Shape::Layers) => {
                    let (layer, mip) = (self.read(&w[1], &[2], I)?, self.read(&w[1], &[3], I)?);
                    format!("bitcast<vec4<f32>>(textureLoad({t}, {at}, {layer}, {mip})).{p}")
                }
                (_, Shape::Cube) => return Err("a cube is not read by points".into()),
                _ => format!("bitcast<vec4<f32>>(textureLoad({t}, {at}, {mip})).{p}"),
            });
        }
        let s = format!(
            "s{}",
            w.get(3)
                .and_then(|s| s.at.first())
                .ok_or("a sampler is missing")?
                .fixed
        );
        let wide: &[usize] = if matches!(r.shape, Shape::Cube | Shape::Solid) {
            &[0, 1, 2]
        } else {
            &[0, 1]
        };
        let at = self.read(&w[1], wide, F)?;
        if source == Source::Depth {
            // read where it is, as the original does with a sampler that does not mix
            return Ok(format!(
                "vec4<f32>(textureLoad({t}, clamp(vec2<i32>({at} * vec2<f32>(textureDimensions({t}))), vec2<i32>(), vec2<i32>(textureDimensions({t})) - 1), 0), 0f, 0f, 1f).{p}"
            ));
        }
        let layer = if r.shape == Shape::Layers {
            format!(", i32(round({}))", self.read(&w[1], &[2], F)?)
        } else {
            String::new()
        };
        let [x, y, z] = i.offset;
        let offset = match (i.offset, r.shape) {
            ([0, 0, 0], _) | (_, Shape::Cube) => String::new(),
            (_, Shape::Solid) => format!(", vec3<i32>({x}, {y}, {z})"),
            _ => format!(", vec2<i32>({x}, {y})"),
        };
        let more =
            |k: usize| -> Result<String> { self.read(w.get(k).ok_or("cut short")?, &[0], F) };
        Ok(match i.op {
            69 => format!("textureSample({t}, {s}, {at}{layer}{offset}).{p}"),
            72 => format!(
                "textureSampleLevel({t}, {s}, {at}{layer}, {}{offset}).{p}",
                more(4)?
            ),
            73 => {
                let (a, b) = (
                    self.read(w.get(4).ok_or("cut short")?, wide, F)?,
                    self.read(w.get(5).ok_or("cut short")?, wide, F)?,
                );
                format!("textureSampleGrad({t}, {s}, {at}{layer}, {a}, {b}{offset}).{p}")
            }
            74 => format!(
                "textureSampleBias({t}, {s}, {at}{layer}, {}{offset}).{p}",
                more(4)?
            ),
            109 => {
                let from = w[3].swizzle[0];
                format!("textureGather({from}, {t}, {s}, {at}{layer}{offset}).{p}")
            }
            _ => {
                return Err(format!(
                    "a way to read textures that is not known: {}",
                    i.op
                ));
            }
        })
    }

    fn entry(&mut self, between: &BTreeMap<u32, Between>) -> Result<()> {
        let p = self.p;
        let how = |b: Between| match b {
            Between::Flat => ("vec4<u32>", " @interpolate(flat)"),
            Between::Smooth => ("vec4<f32>", ""),
            Between::Screen => ("vec4<f32>", " @interpolate(linear)"),
        };
        let mut comes = Vec::new();
        let mut before = String::new();
        for &(r, s) in &p.systems {
            let (arg, set) = match (s, p.pixel) {
                // the original gives the distance here, and WGSL one over it
                (System::Position, true) => (
                    "@builtin(position) place: vec4<f32>",
                    format!("v{r} = bitcast<vec4<u32>>(vec4<f32>(place.xyz, 1f / place.w));"),
                ),
                (System::Front, true) => (
                    "@builtin(front_facing) front: bool",
                    format!("v{r}.{} = select(0u, 4294967295u, front);", self.part(r, s)),
                ),
                (System::Corner, false) => (
                    "@builtin(vertex_index) corner: u32",
                    format!("v{r}.{} = corner;", self.part(r, s)),
                ),
                (System::Copy, false) => (
                    "@builtin(instance_index) copy: u32",
                    format!("v{r}.{} = copy;", self.part(r, s)),
                ),
                _ => continue,
            };
            comes.push(arg.to_string());
            let _ = writeln!(before, "    {set}");
        }
        if p.pixel {
            for (r, b) in self.p.takes() {
                let (of, how) = how(b);
                comes.push(format!("@location({r}){how} i{r}: {of}"));
                let set = if b == Between::Flat {
                    format!("i{r}")
                } else {
                    format!("bitcast<vec4<u32>>(i{r})")
                };
                // a system value can share the register
                let _ = writeln!(before, "    v{r} = {set};");
            }
        } else {
            for s in p.corners() {
                comes.push(format!(
                    "@location({}) a{}: vec4<{}>",
                    s.index,
                    s.index,
                    s.kind.name()
                ));
                let _ = writeln!(
                    before,
                    "    v{} = bitcast<vec4<u32>>(a{});",
                    s.register, s.index
                );
            }
        }
        let mut o = String::new();
        if p.pixel {
            let depth = p.outputs.iter().any(|s| s.name.starts_with("SV_DEPTH"));
            let color = p
                .outputs
                .iter()
                .find(|s| s.name == "SV_TARGET" && s.index == 0);
            o.push_str("\nstruct Out {\n");
            if color.is_some() {
                o.push_str("    @location(0) color: vec4<f32>,\n");
            }
            if depth {
                o.push_str("    @builtin(frag_depth) depth: f32,\n");
            }
            let _ = writeln!(
                o,
                "}}\n\n@fragment fn main({}) -> Out {{\n{before}    program();\n    var out: Out;",
                comes.join(", ")
            );
            if let Some(c) = color {
                let _ = writeln!(o, "    out.color = bitcast<vec4<f32>>(o{});", c.register);
            }
            if depth {
                o.push_str("    out.depth = bitcast<f32>(depth);\n");
            }
        } else {
            let there = self.registers(&p.outputs);
            o.push_str("\nstruct Out {\n    @builtin(position) place: vec4<f32>,\n");
            for (r, b) in between {
                let (of, how) = how(*b);
                let _ = writeln!(o, "    @location({r}){how} o{r}: {of},");
            }
            let _ = writeln!(
                o,
                "}}\n\n@vertex fn main({}) -> Out {{\n{before}    program();\n    var out: Out;",
                comes.join(", ")
            );
            let place = p
                .position_out
                .ok_or("a program of corners without a place")?;
            let _ = writeln!(o, "    out.place = bitcast<vec4<f32>>(o{place});");
            for (r, b) in between.iter().filter(|(r, _)| there.contains_key(r)) {
                let _ = if *b == Between::Flat {
                    writeln!(o, "    out.o{r} = o{r};")
                } else {
                    writeln!(o, "    out.o{r} = bitcast<vec4<f32>>(o{r});")
                };
            }
        }
        o.push_str("    return out;\n}\n");
        self.text.push_str(&o);
        Ok(())
    }

    /// Which part of a register a system value is in.
    fn part(&self, register: u32, s: System) -> char {
        let name = match s {
            System::Front => "SV_ISFRONTFACE",
            System::Corner => "SV_VERTEXID",
            System::Copy => "SV_INSTANCEID",
            System::Position => "SV_POSITION",
        };
        let found = self
            .p
            .inputs
            .iter()
            .find(|i| i.register == register && i.name == name);
        XYZW[found.map_or(0, |i| i.mask.trailing_zeros() as usize).min(3)]
    }
}

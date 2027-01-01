//! The settings of an object, by their names.

use crate::bytes::Reader;
use crate::package::{Export, Package};
use crate::usmap::{Kind, Mappings};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Nothing, zero, no, or an empty text or list, whatever the setting is.
    Zero,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// Vectors, turns and colours. Colours with whole numbers come as 0 to 255.
    Numbers(Vec<f64>),
    Text(String),
    /// An object by its place in the package, above zero one of its own and below zero another's.
    Object(i32),
    Struct(Settings),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
    /// Something that Railshot has no use for.
    Other,
}

/// Settings that differ from those of the template.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings(pub Vec<(String, u32, Value)>);

impl Settings {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(n, i, _)| *i == 0 && n.eq_ignore_ascii_case(name)).map(|p| &p.2)
    }
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.get(name)? {
            Value::Zero => Some(0.0),
            Value::Int(n) => Some(*n as f64),
            Value::Float(n) => Some(*n),
            _ => None,
        }
    }
    pub fn yes(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            Value::Zero => Some(false),
            Value::Bool(b) => Some(*b),
            Value::Int(n) => Some(*n != 0),
            _ => None,
        }
    }
    pub fn numbers<const N: usize>(&self, name: &str) -> Option<[f64; N]> {
        match self.get(name)? {
            Value::Zero => Some([0.0; N]),
            Value::Numbers(all) => all.get(..N)?.try_into().ok(),
            _ => None,
        }
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }
    pub fn object(&self, name: &str) -> Option<i32> {
        match self.get(name)? {
            Value::Zero => Some(0),
            Value::Object(i) => Some(*i),
            _ => None,
        }
    }
    pub fn list(&self, name: &str) -> &[Value] {
        match self.get(name) {
            Some(Value::List(all)) => all,
            _ => &[],
        }
    }
    pub fn group(&self, name: &str) -> Option<&Settings> {
        match self.get(name)? {
            Value::Struct(s) => Some(s),
            _ => None,
        }
    }
}

/// Reads one object of a package.
pub struct Objects<'a> {
    pub r: Reader<'a>,
    pub package: &'a Package,
    pub mappings: &'a Mappings,
    deep: usize,
}

/// A setting on its way: in a list, its names are written differently.
#[derive(Clone, Copy, PartialEq)]
enum In {
    Alone,
    List,
}

impl<'a> Objects<'a> {
    pub fn new(package: &'a Package, mappings: &'a Mappings, export: &Export) -> Result<Self, String> {
        let end = export.at.checked_add(export.size).filter(|e| *e <= package.data.len()).ok_or("an object reaches past the end of its package")?;
        Ok(Self { r: Reader { data: &package.data[..end], at: export.at }, package, mappings, deep: 0 })
    }
    pub fn name(&mut self) -> Result<String, String> {
        crate::package::name(&self.package.names, &mut self.r)
    }

    /// The settings of a whole object, up to where its class writes what it likes.
    pub fn object(&mut self, class: &str, export: &Export) -> Result<Settings, String> {
        let out = self.settings(class)?;
        // Objects that aren't templates of a class can have a number of their own.
        if export.flags & 0x10 == 0 && self.r.flag()? {
            self.r.skip(16)?;
        }
        Ok(out)
    }

    pub fn settings(&mut self, class: &str) -> Result<Settings, String> {
        self.deep += 1;
        if self.deep > 60 {
            return Err("its settings go too deep".into());
        }
        let out = if self.package.short { self.short(class) } else { self.tagged() };
        self.deep -= 1;
        out.map_err(|e| if e.contains(class) { e } else { format!("{class}: {e}") })
    }

    /// Settings without their names, by their place in the list of their class.
    fn short(&mut self, class: &str) -> Result<Settings, String> {
        let mut parts = vec![];
        let mut zeros = 0;
        loop {
            let n = self.r.u16()?;
            let (skip, has_zeros, last, values) = (n & 0x7f, n & 0x80 != 0, n & 0x100 != 0, n >> 9);
            parts.push((skip as usize, has_zeros, values as usize));
            zeros += if has_zeros { values as usize } else { 0 };
            if last {
                break;
            }
        }
        let mask = self.r.take(match zeros {
            0 => 0,
            1..=8 => 1,
            9..=16 => 2,
            n => n.div_ceil(32) * 4,
        })?;
        let mut out = vec![];
        let (mut at, mut zero) = (0, 0);
        for (skip, has_zeros, values) in parts {
            at += skip;
            for _ in 0..values {
                let is_zero = has_zeros && mask[zero / 8] >> (zero % 8) & 1 != 0;
                zero += has_zeros as usize;
                let (name, index, kind) = self.place(class, at)?;
                let value = if is_zero { Value::Zero } else { self.value(kind, In::Alone, 0).map_err(|e| format!("{name}: {e}"))? };
                out.push((name.to_string(), index, value));
                at += 1;
            }
        }
        Ok(Settings(out))
    }

    /// The setting at a place, counted through the class and then the ones it is built on.
    fn place(&self, class: &str, at: usize) -> Result<(&'a str, u32, &'a Kind), String> {
        let mappings = self.mappings;
        let mut left = at;
        let mut of = mappings.find(class).ok_or_else(|| format!("the usmap doesn't have the type {class}"))?;
        for _ in 0..100 {
            if left < of.places as usize {
                let p = of.properties.iter().find(|p| (p.index as usize..p.index as usize + p.count.max(1) as usize).contains(&left));
                return p.map(|p| (p.name.as_str(), (left - p.index as usize) as u32, &p.kind)).ok_or_else(|| format!("{class} has no setting at {at}"));
            }
            left -= of.places as usize;
            match of.parent.as_deref().and_then(|p| mappings.find(p)) {
                Some(p) => of = p,
                None => break,
            }
        }
        Err(format!("{class} has no setting at {at}"))
    }

    /// Settings with their names and kinds in front.
    fn tagged(&mut self) -> Result<Settings, String> {
        let mut out = vec![];
        let (_, five) = self.package.files;
        loop {
            let name = self.name()?;
            if name == "None" {
                break;
            }
            let (kind, size, index, yes);
            if five >= 1012 {
                kind = self.whole_kind(0)?;
                size = self.r.i32()?;
                let flags = self.r.u8()?;
                index = if flags & 1 != 0 { self.r.u32()? } else { 0 };
                if flags & 2 != 0 {
                    self.r.skip(16)?;
                }
                if flags & 4 != 0 {
                    self.extension()?;
                }
                yes = flags & 0x10 != 0;
            } else {
                let kind_name = self.name()?;
                size = self.r.i32()?;
                index = self.r.u32()?;
                let (k, y) = self.old_kind(&kind_name)?;
                (kind, yes) = (k, y);
                if self.r.u8()? != 0 {
                    self.r.skip(16)?;
                }
                if five >= 1011 {
                    self.extension()?;
                }
            }
            let end = usize::try_from(size).ok().and_then(|n| self.r.at.checked_add(n)).filter(|e| *e <= self.r.data.len()).ok_or("a setting is too long")?;
            let value = if kind == Kind::Bool { Value::Bool(yes) } else { self.value(&kind, In::Alone, size as usize).unwrap_or(Value::Other) };
            self.r.at = end;
            out.push((name, index, value));
        }
        Ok(Settings(out))
    }

    fn extension(&mut self) -> Result<(), String> {
        if self.r.u8()? & 2 != 0 {
            self.r.skip(5)?;
        }
        Ok(())
    }

    /// The kind of a setting as Unreal 5.4 and newer write it, with everything in it.
    fn whole_kind(&mut self, deep: usize) -> Result<Kind, String> {
        let name = self.name()?;
        let n = self.r.u32()?;
        if deep > 20 || n > 20 {
            return Err("a kind of setting is damaged".into());
        }
        let one = |s: &mut Self| -> Result<Box<Kind>, String> { Ok(Box::new(s.whole_kind(deep + 1)?)) };
        // Kinds of their own, such as the name of a struct, come as an unknown kind here.
        let text = |s: &mut Self| -> Result<String, String> {
            let text = s.name()?;
            for _ in 0..s.r.u32()? {
                s.whole_kind(deep + 1)?;
            }
            Ok(text)
        };
        let (kind, used) = match name.as_str() {
            "ArrayProperty" if n > 0 => (Kind::Array(one(self)?), 1),
            "SetProperty" if n > 0 => (Kind::Set(one(self)?), 1),
            "OptionalProperty" if n > 0 => (Kind::Optional(one(self)?), 1),
            "MapProperty" if n > 1 => (Kind::Map(one(self)?, one(self)?), 2),
            "StructProperty" if n > 0 => (Kind::Struct(text(self)?), 1),
            "EnumProperty" | "ByteProperty" if n > 0 => (Kind::Enum(Box::new(Kind::Byte), text(self)?), 1),
            _ => (simple(&name), 0),
        };
        for _ in used..n {
            self.whole_kind(deep + 1)?;
        }
        Ok(kind)
    }

    fn old_kind(&mut self, name: &str) -> Result<(Kind, bool), String> {
        let one = |s: &mut Self| -> Result<Box<Kind>, String> { Ok(Box::new(simple(&s.name()?))) };
        let mut yes = false;
        let kind = match name {
            "StructProperty" => {
                let of = self.name()?;
                self.r.skip(16)?;
                Kind::Struct(of)
            }
            "BoolProperty" => {
                yes = self.r.u8()? != 0;
                Kind::Bool
            }
            "ByteProperty" | "EnumProperty" => match self.name()?.as_str() {
                "None" => Kind::Byte,
                of => Kind::Enum(Box::new(Kind::Byte), of.into()),
            },
            "ArrayProperty" => Kind::Array(one(self)?),
            "SetProperty" => Kind::Set(one(self)?),
            "OptionalProperty" => Kind::Optional(one(self)?),
            "MapProperty" => Kind::Map(one(self)?, one(self)?),
            _ => simple(name),
        };
        Ok((kind, yes))
    }

    fn value(&mut self, kind: &Kind, place: In, size: usize) -> Result<Value, String> {
        let short = self.package.short;
        Ok(match kind {
            Kind::Byte => Value::Int(self.r.u8()? as i64),
            Kind::Bool => Value::Bool(self.r.u8()? != 0),
            Kind::Int8 => Value::Int(self.r.i8()? as i64),
            Kind::Int16 => Value::Int(self.r.i16()? as i64),
            Kind::UInt16 => Value::Int(self.r.u16()? as i64),
            Kind::Int => Value::Int(self.r.i32()? as i64),
            Kind::UInt32 => Value::Int(self.r.u32()? as i64),
            Kind::Int64 | Kind::UInt64 => Value::Int(self.r.i64()?),
            Kind::Float => Value::Float(self.r.f32()? as f64),
            Kind::Double => Value::Float(self.r.f64()?),
            Kind::Object | Kind::WeakObject => Value::Object(self.r.i32()?),
            Kind::Interface => Value::Object(self.r.i32()?),
            Kind::Name => Value::Text(self.name()?),
            Kind::Str | Kind::Utf8Str | Kind::AnsiStr => Value::Text(self.r.string()?),
            Kind::Text => Value::Text(self.text(0)?),
            Kind::LazyObject => {
                self.r.skip(16)?;
                Value::Other
            }
            Kind::SoftObject => Value::Text(self.soft()?),
            Kind::Delegate => {
                self.r.skip(12)?;
                Value::Other
            }
            Kind::MulticastDelegate => {
                let n = self.r.count(12)?;
                self.r.skip(n * 12)?;
                Value::Other
            }
            Kind::FieldPath => {
                let n = self.r.count(8)?;
                self.r.skip(n * 8 + 4)?;
                Value::Other
            }
            Kind::Enum(inner, name) => {
                if !short {
                    return Ok(Value::Text(last(&self.name()?)));
                }
                let n = match self.value(inner, place, 0)? {
                    Value::Int(n) => n,
                    _ => 0,
                };
                let known = self.mappings.find_enum(name).and_then(|e| e.values.iter().find(|v| v.0 == n));
                known.map_or(Value::Int(n), |v| Value::Text(last(&v.1)))
            }
            Kind::Optional(inner) => {
                if self.r.flag()? {
                    self.value(inner, In::List, 0)?
                } else {
                    Value::Zero
                }
            }
            Kind::Struct(name) => self.group(name)?,
            Kind::Array(inner) => {
                let n = self.r.count(0)?;
                let mut inner = (**inner).clone();
                if !short && self.package.files.1 < 1012 && matches!(inner, Kind::Struct(_)) {
                    // The kind of the structs stands once in front of all.
                    self.r.skip(16 + 8)?;
                    inner = Kind::Struct(self.name()?);
                    self.r.skip(16)?;
                    if self.r.u8()? != 0 {
                        self.r.skip(16)?;
                    }
                    if self.package.files.1 >= 1011 {
                        self.extension()?;
                    }
                }
                if !short && inner == Kind::Byte && n > 0 && size.saturating_sub(4) / n > 1 {
                    inner = Kind::Name;
                }
                self.many(&inner, n)?
            }
            Kind::Set(inner) => {
                let gone = self.r.count(0)?;
                self.many(inner, gone)?;
                let n = self.r.count(0)?;
                self.many(inner, n)?
            }
            Kind::Map(key, value) => {
                let gone = self.r.count(0)?;
                self.many(key, gone)?;
                let mut all = vec![];
                for _ in 0..self.r.count(0)? {
                    all.push((self.value(key, In::List, 0)?, self.value(value, In::List, 0)?));
                }
                Value::Map(all)
            }
            Kind::Unknown => return Err("its kind isn't known".into()),
        })
    }

    fn many(&mut self, inner: &Kind, n: usize) -> Result<Value, String> {
        // A list of things that take no room can't be longer than this in a real file.
        if n > self.r.left() && n > 4096 {
            return Err("a list is too long".into());
        }
        let mut all = Vec::with_capacity(n.min(1 << 16));
        for _ in 0..n {
            all.push(self.value(inner, In::List, 0)?);
        }
        Ok(Value::List(all))
    }

    /// The path of an object that is loaded later, such as `/Game/Maps/Town.Town`.
    fn soft(&mut self) -> Result<String, String> {
        if self.package.files.1 >= 1007 {
            let (package, asset) = (self.name()?, self.name()?);
            self.r.string()?;
            return Ok(if package == "None" { String::new() } else { format!("{package}.{asset}") });
        }
        let path = self.name()?;
        self.r.string()?;
        Ok(if path == "None" { String::new() } else { path })
    }

    fn text(&mut self, deep: usize) -> Result<String, String> {
        if deep > 20 {
            return Err("a text goes too deep".into());
        }
        self.r.skip(4)?;
        Ok(match self.r.i8()? {
            -1 => {
                if self.r.flag()? {
                    self.r.string()?
                } else {
                    String::new()
                }
            }
            0 => {
                self.r.string()?;
                self.r.string()?;
                self.r.string()?
            }
            1 => {
                let text = self.text(deep + 1)?;
                for _ in 0..self.r.count(5)? {
                    self.r.string()?;
                    self.argument(deep)?;
                }
                text
            }
            2 => {
                let text = self.text(deep + 1)?;
                for _ in 0..self.r.count(1)? {
                    self.argument(deep)?;
                }
                text
            }
            10 => {
                let text = self.text(deep + 1)?;
                self.r.skip(1)?;
                text
            }
            11 => {
                self.name()?;
                self.r.string()?
            }
            n => return Err(format!("texts of the kind {n} aren't known")),
        })
    }
    fn argument(&mut self, deep: usize) -> Result<(), String> {
        match self.r.u8()? {
            0 if !self.package.version.five(1) => self.r.skip(4),
            0 | 1 | 3 => self.r.skip(8),
            2 => self.r.skip(4),
            4 => self.text(deep + 1).map(drop),
            5 => self.r.skip(1),
            _ => Err("a text is damaged".into()),
        }
    }

    fn floats(&mut self, n: usize) -> Result<Value, String> {
        Ok(Value::Numbers((0..n).map(|_| self.r.f32().map(|v| v as f64)).collect::<Result<_, _>>()?))
    }
    fn doubles(&mut self, n: usize) -> Result<Value, String> {
        Ok(Value::Numbers((0..n).map(|_| self.r.f64()).collect::<Result<_, _>>()?))
    }
    /// Numbers that got twice as exact with Unreal 5.
    pub fn exact(&mut self, n: usize) -> Result<Value, String> {
        if self.package.files.1 >= 1004 { self.doubles(n) } else { self.floats(n) }
    }

    /// Groups of settings. Some of them are written in a way of their own.
    fn group(&mut self, name: &str) -> Result<Value, String> {
        let version = self.package.version;
        Ok(match name {
            "Vector" | "Rotator" | "Vector_NetQuantize" | "Vector_NetQuantize10" | "Vector_NetQuantize100" | "Vector_NetQuantizeNormal" => self.exact(3)?,
            "Vector2D" => self.exact(2)?,
            "Vector4" | "Quat" | "Plane" | "Sphere" => self.exact(4)?,
            "TwoVectors" => self.exact(6)?,
            "Matrix" => self.exact(16)?,
            "Vector2f" | "DeprecateSlateVector2D" => self.floats(2)?,
            "Vector3f" | "Rotator3f" => self.floats(3)?,
            "Vector4f" | "Quat4f" | "Plane4f" | "Sphere3f" | "LinearColor" => self.floats(4)?,
            "Matrix44f" => self.floats(16)?,
            "Transform3f" => self.floats(10)?,
            "Vector3d" | "Rotator3d" => self.doubles(3)?,
            "Vector4d" | "Quat4d" | "Plane4d" | "Sphere3d" => self.doubles(4)?,
            "Transform3d" => self.doubles(10)?,
            "Box" | "Box2D" | "Box2f" | "Box3f" => {
                let n = if name.contains('2') { 4 } else { 6 };
                let out = if name.ends_with('f') { self.floats(n)? } else { self.exact(n)? };
                self.r.skip(1)?;
                out
            }
            "Color" => {
                let c = self.r.take(4)?;
                Value::Numbers([c[2], c[1], c[0], c[3]].map(f64::from).to_vec())
            }
            "IntPoint" | "Int32Point" | "IntVector2" | "Int32Vector2" | "IntVector" | "IntVector4" | "UintVector" | "UintVector2" | "UintVector4" => {
                let n = match name {
                    "IntVector" | "UintVector" => 3,
                    "IntVector4" | "UintVector4" => 4,
                    _ => 2,
                };
                Value::Numbers((0..n).map(|_| self.r.i32().map(f64::from)).collect::<Result<_, _>>()?)
            }
            "AnimationAttributeIdentifier" => {
                self.name()?;
                self.name()?;
                self.r.skip(4)?;
                Value::Text(self.soft()?)
            }
            "AttributeCurve" => {
                let n = self.r.count(4)?;
                self.r.skip(n * 4)?;
                let of = self.soft()?;
                if !of.is_empty() {
                    self.many(&Kind::Struct(last(&of).rsplit('.').next().unwrap_or_default().into()), n)?;
                }
                Value::Other
            }
            "DateTime" | "Timespan" => Value::Int(self.r.i64()?),
            "FrameNumber" | "NavAgentSelector" => Value::Int(self.r.i32()? as i64),
            "MovieSceneSequenceID" | "MovieSceneTrackIdentifier" | "MovieSceneSegmentIdentifier" => Value::Int(self.r.u32()? as i64),
            "Guid" => {
                self.r.skip(16)?;
                Value::Other
            }
            "SoftObjectPath" | "SoftClassPath" | "StringAssetReference" | "StringClassReference" => Value::Text(self.soft()?),
            "GameplayTagContainer" => {
                let n = self.r.count(8)?;
                self.many(&Kind::Name, n)?
            }
            "RichCurveKey" => {
                let modes = self.r.take(3)?;
                let mut all = vec![];
                for _ in 0..6 {
                    all.push(self.r.f32()? as f64);
                }
                all.push(modes[0] as f64);
                Value::Numbers(all)
            }
            "SimpleCurveKey" => self.floats(2)?,
            // Which layer of a material lies on which: three numbers for each, two for what it shows, and the first one.
            "MaterialLayersFunctionsTree" => {
                for size in [12, 8] {
                    let n = self.r.count(size)?;
                    self.r.skip(n * size)?;
                }
                self.r.skip(4)?;
                Value::Other
            }
            "PerPlatformFloat" | "PerPlatformInt" | "PerPlatformBool" | "PerPlatformFrameRate" => {
                self.r.skip(4)?;
                match name {
                    "PerPlatformFloat" => Value::Float(self.r.f32()? as f64),
                    "PerPlatformFrameRate" => {
                        self.r.skip(8)?;
                        Value::Other
                    }
                    _ => Value::Int(self.r.i32()? as i64),
                }
            }
            "PerQualityLevelInt" | "PerQualityLevelFloat" => {
                self.r.skip(4)?;
                let float = name.ends_with("Float");
                let value = if float { Value::Float(self.r.f32()? as f64) } else { Value::Int(self.r.i32()? as i64) };
                let n = self.r.count(8)?;
                self.r.skip(n * 8)?;
                value
            }
            "ExpressionInput" | "MaterialAttributesInput" | "ScalarMaterialInput" | "VectorMaterialInput" | "Vector2MaterialInput" | "ColorMaterialInput" => {
                if version.five(1) {
                    self.r.skip(4)?;
                }
                self.r.skip(4 + 8 + 20)?;
                if !version.five(2) {
                    self.r.skip(8)?;
                }
                let n = match name {
                    "ScalarMaterialInput" => 1,
                    "ColorMaterialInput" if version.five(6) => 4,
                    "ColorMaterialInput" => 1,
                    "VectorMaterialInput" => 3,
                    "Vector2MaterialInput" => 2,
                    _ => return Ok(Value::Other),
                };
                if self.r.flag()? { self.floats(n)? } else { self.floats(n).map(|_| Value::Other)? }
            }
            "SkeletalMeshSamplingLODBuiltData" => {
                let n = self.r.count(4)?;
                self.r.skip(n * 4)?;
                let n = self.r.count(4)?;
                self.r.skip(n * 4 + 4)?;
                Value::Other
            }
            "FontData" => {
                if self.r.flag()? {
                    if self.r.i32()? == 0 {
                        self.r.string()?;
                        self.r.skip(2)?;
                    }
                    self.r.skip(4)?;
                }
                Value::Other
            }
            "InstancedStruct" => {
                self.r.skip(1 + 4)?;
                let n = self.r.count(1)?;
                self.r.skip(n)?;
                Value::Other
            }
            _ => Value::Struct(self.settings(name)?),
        })
    }
}

pub(crate) fn simple(name: &str) -> Kind {
    match name.strip_suffix("Property").unwrap_or(name) {
        "Byte" => Kind::Byte,
        "Bool" => Kind::Bool,
        "Int" => Kind::Int,
        "Int8" => Kind::Int8,
        "Int16" => Kind::Int16,
        "Int64" => Kind::Int64,
        "UInt16" => Kind::UInt16,
        "UInt32" => Kind::UInt32,
        "UInt64" => Kind::UInt64,
        "Float" => Kind::Float,
        "Double" => Kind::Double,
        "Object" | "Class" | "ObjectPtr" | "ClassPtr" => Kind::Object,
        "WeakObject" => Kind::WeakObject,
        "LazyObject" => Kind::LazyObject,
        "SoftObject" | "SoftClass" => Kind::SoftObject,
        "Interface" => Kind::Interface,
        "Name" => Kind::Name,
        "Str" => Kind::Str,
        "Utf8Str" => Kind::Utf8Str,
        "AnsiStr" => Kind::AnsiStr,
        "Text" => Kind::Text,
        "Delegate" => Kind::Delegate,
        "MulticastDelegate" | "MulticastInlineDelegate" | "MulticastSparseDelegate" => Kind::MulticastDelegate,
        "FieldPath" => Kind::FieldPath,
        "Enum" => Kind::Enum(Box::new(Kind::Byte), String::new()),
        "Struct" => Kind::Struct(String::new()),
        _ => Kind::Unknown,
    }
}

/// `BLEND_Masked` of `EBlendMode::BLEND_Masked`.
fn last(name: &str) -> String {
    name.rsplit("::").next().unwrap_or(name).to_string()
}

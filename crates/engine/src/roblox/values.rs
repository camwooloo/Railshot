//! What Roblox knows: its classes with their properties, and values written as json turned into what they need.

use crate::scene::Rgb;
use rbx_reflection::{
    ClassDescriptor, ClassTag, DataType, PropertyDescriptor, PropertyKind, ReflectionDatabase,
};
use rbx_types::*;
use serde_json::Value;

pub fn known() -> &'static ReflectionDatabase<'static> {
    rbx_reflection_database::get_bundled()
}
pub fn class(name: &str) -> Option<&'static ClassDescriptor<'static>> {
    known().classes.get(name)
}
pub fn is_class(name: &str) -> bool {
    class(name).is_some()
}
pub fn can_make(name: &str) -> bool {
    class(name).is_some_and(|c| {
        !c.tags.contains(&ClassTag::NotCreatable) && !c.tags.contains(&ClassTag::Service)
    })
}
pub fn is_a(name: &str, base: &str) -> bool {
    class(name).is_some_and(|c| known().superclasses_iter(c).any(|s| s.name == base))
}
/// A property of a class or of what it is built on. Other names for the same lead to the real one.
pub fn property(name: &str, of: &str) -> Option<&'static PropertyDescriptor<'static>> {
    let c = class(of)?;
    let p = known()
        .superclasses_iter(c)
        .find_map(|s| s.properties.get(name))?;
    match &p.kind {
        PropertyKind::Alias { alias_for } => known()
            .superclasses_iter(c)
            .find_map(|s| s.properties.get(alias_for)),
        _ => Some(p),
    }
}
pub fn enum_item(kind: &str, name: &str) -> Option<u32> {
    known().enums.get(kind)?.items.get(name).copied()
}

pub fn color(c: Rgb) -> Color3uint8 {
    Color3uint8::new(c.0[0], c.0[1], c.0[2])
}
fn color3(c: Rgb) -> Color3 {
    Color3::new(
        c.0[0] as f32 / 255.0,
        c.0[1] as f32 / 255.0,
        c.0[2] as f32 / 255.0,
    )
}

/// A value as AI tools and scene files write it, for this property of this class.
pub fn value(of: &str, name: &str, v: &Value) -> Result<Variant, String> {
    let p =
        property(name, of).ok_or_else(|| format!("a {of} of Roblox has no property '{name}'"))?;
    let wrong = |needs: &str| format!("{of}.{name} needs {needs}, not {v}");
    let number = || v.as_f64().ok_or_else(|| wrong("a number"));
    let list = |n: usize, needs: &str| -> Result<Vec<f32>, String> {
        let l: Vec<f32> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|x| x as f32)
            .collect();
        if l.len() == n {
            Ok(l)
        } else {
            Err(wrong(needs))
        }
    };
    let paint = |v: &Value| {
        v.as_str()
            .and_then(Rgb::parse)
            .map(color3)
            .ok_or_else(|| wrong("a colour like \"#ff8800\""))
    };
    Ok(match &p.data_type {
        DataType::Enum(kind) => {
            let word = v
                .as_str()
                .ok_or_else(|| wrong(&format!("a name from Enum.{kind}")))?;
            let word = word.rsplit('.').next().unwrap_or(word);
            Variant::Enum(Enum::from_u32(enum_item(kind, word).ok_or_else(|| {
                let mut all: Vec<&str> = known()
                    .enums
                    .get(kind)
                    .map(|e| e.items.keys().copied().collect())
                    .unwrap_or_default();
                all.sort();
                all.truncate(60);
                format!("Enum.{kind} has no '{word}'. It has: {}", all.join(", "))
            })?))
        }
        DataType::Value(t) => match t {
            VariantType::Bool => Variant::Bool(v.as_bool().ok_or_else(|| wrong("true or false"))?),
            VariantType::Float32 => Variant::Float32(number()? as f32),
            VariantType::Float64 => Variant::Float64(number()?),
            VariantType::Int32 => Variant::Int32(number()? as i32),
            VariantType::Int64 => Variant::Int64(number()? as i64),
            VariantType::String => {
                Variant::String(v.as_str().ok_or_else(|| wrong("words"))?.into())
            }
            VariantType::ContentId => Variant::ContentId(
                asset(v)
                    .ok_or_else(|| {
                        wrong("the id of an asset, such as 1234567 or \"rbxassetid://1234567\"")
                    })?
                    .into(),
            ),
            VariantType::Content => {
                Variant::Content(Content::from_uri(asset(v).ok_or_else(|| {
                    wrong("the id of an asset, such as 1234567 or \"rbxassetid://1234567\"")
                })?))
            }
            VariantType::Color3 => Variant::Color3(paint(v)?),
            VariantType::Color3uint8 => Variant::Color3uint8(paint(v)?.into()),
            VariantType::Vector3 => list(3, "three numbers")
                .map(|l| Variant::Vector3(Vector3::new(l[0], l[1], l[2])))?,
            VariantType::Vector2 => {
                list(2, "two numbers").map(|l| Variant::Vector2(Vector2::new(l[0], l[1])))?
            }
            VariantType::UDim => {
                list(2, "[part, pixels]").map(|l| Variant::UDim(UDim::new(l[0], l[1] as i32)))?
            }
            VariantType::UDim2 => {
                list(4, "[part of the width, pixels, part of the height, pixels]").map(|l| {
                    Variant::UDim2(UDim2::new(
                        UDim::new(l[0], l[1] as i32),
                        UDim::new(l[2], l[3] as i32),
                    ))
                })?
            }
            VariantType::NumberRange => match v.as_f64() {
                Some(n) => Variant::NumberRange(NumberRange::new(n as f32, n as f32)),
                None => list(2, "a number or [lowest, highest]")
                    .map(|l| Variant::NumberRange(NumberRange::new(l[0], l[1])))?,
            },
            VariantType::NumberSequence => {
                let key = |t: f32, v: f32| NumberSequenceKeypoint::new(t, v, 0.0);
                let keypoints = match v.as_f64() {
                    Some(n) => vec![key(0.0, n as f32), key(1.0, n as f32)],
                    None => {
                        let all: Option<Vec<(f32, f32)>> = v.as_array().and_then(|a| {
                            a.iter()
                                .map(|k| Some((k[0].as_f64()? as f32, k[1].as_f64()? as f32)))
                                .collect()
                        });
                        let all = all
                            .filter(|a| a.len() >= 2 && a[0].0 == 0.0 && a[a.len() - 1].0 == 1.0)
                            .ok_or_else(|| wrong("a number, or [[0, first], ..., [1, last]]"))?;
                        all.into_iter().map(|(t, v)| key(t, v)).collect()
                    }
                };
                Variant::NumberSequence(NumberSequence { keypoints })
            }
            VariantType::ColorSequence => {
                let colors: Vec<Color3> = match v.as_array() {
                    Some(a) => a.iter().map(paint).collect::<Result<_, _>>()?,
                    None => vec![paint(v)?; 2],
                };
                if colors.len() < 2 {
                    return Err(wrong("a colour, or a list of at least two"));
                }
                let last = (colors.len() - 1) as f32;
                Variant::ColorSequence(ColorSequence {
                    keypoints: colors
                        .into_iter()
                        .enumerate()
                        .map(|(i, c)| ColorSequenceKeypoint::new(i as f32 / last, c))
                        .collect(),
                })
            }
            VariantType::Font => {
                let family = v
                    .as_str()
                    .ok_or_else(|| wrong("the name of a font family such as \"FredokaOne\""))?;
                let family = if family.contains(':') {
                    family.into()
                } else {
                    format!("rbxasset://fonts/families/{family}.json")
                };
                Variant::Font(Font::new(&family, FontWeight::Regular, FontStyle::Normal))
            }
            _ => return Err(format!("{of}.{name} can't be set here. A script can do it")),
        },
        _ => return Err(format!("{of}.{name} can't be set here. A script can do it")),
    })
}

fn asset(v: &Value) -> Option<String> {
    if let Some(n) = v.as_u64() {
        return Some(format!("rbxassetid://{n}"));
    }
    let t = v.as_str()?;
    if t.is_empty() {
        return Some(String::new());
    }
    if t.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("rbxassetid://{t}"));
    }
    [
        "rbxassetid://",
        "rbxasset://",
        "rbxthumb://",
        "https://www.roblox.com/",
        "http://www.roblox.com/",
    ]
    .iter()
    .any(|s| t.starts_with(s))
    .then(|| t.into())
}

/// A setting of an object as an attribute. Roblox has no lists, so those with other things than three numbers are left out.
pub fn attribute(v: &Value) -> Option<Variant> {
    Some(match v {
        Value::Bool(b) => Variant::Bool(*b),
        Value::Number(n) => Variant::Float64(n.as_f64()?),
        Value::String(s) => match Rgb::parse(s) {
            Some(c) => Variant::Color3(color3(c)),
            None => Variant::String(s.clone()),
        },
        Value::Array(a) if a.len() == 3 => {
            let n: Vec<f32> = a
                .iter()
                .filter_map(Value::as_f64)
                .map(|n| n as f32)
                .collect();
            let [x, y, z] = n[..] else { return None };
            Variant::Vector3(Vector3::new(x, y, z))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values_fit_their_properties() {
        assert!(
            matches!(value("Part", "Transparency", &json!(0.5)), Ok(Variant::Float32(v)) if v == 0.5)
        );
        assert!(matches!(
            value("Part", "Color", &json!("#ff0000")),
            Ok(Variant::Color3uint8(_) | Variant::Color3(_))
        ));
        assert!(
            matches!(value("Part", "Material", &json!("Neon")), Ok(Variant::Enum(e)) if e.to_u32() == 288)
        );
        assert!(matches!(
            value("Part", "Material", &json!("Enum.Material.Neon")),
            Ok(Variant::Enum(_))
        ));
        assert!(matches!(
            value("TextLabel", "Size", &json!([1, 0, 0, 40])),
            Ok(Variant::UDim2(_))
        ));
        assert!(
            value("Part", "Colour", &json!("#ff0000"))
                .unwrap_err()
                .contains("no property")
        );
        assert!(
            value("Part", "Material", &json!("Neonn"))
                .unwrap_err()
                .contains("Neon,")
        );
        assert!(value("Part", "Transparency", &json!("half")).is_err());
        assert!(
            can_make("Part")
                && !can_make("Workspace")
                && !can_make("BasePart")
                && is_a("Part", "BasePart")
        );
    }
}

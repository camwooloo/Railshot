//! What a game tells its screens: named values, words with values in them, and conditions.

use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, Value>;

/// Everything that an element can show.
#[derive(Clone, Copy)]
pub struct Known<'a> {
    pub values: &'a Values,
    /// The player's settings, as "setting:volume".
    pub settings: &'a Values,
    /// The words for the keys of actions, as "key:jump".
    pub keys: &'a BTreeMap<String, String>,
    /// The entry of a list that this copy is for, and its number from 1.
    pub item: Option<(&'a Value, usize)>,
}

impl<'a> Known<'a> {
    pub fn get(&self, name: &str) -> Option<Cow<'a, Value>> {
        let name = name.trim();
        if let Some(s) = name.strip_prefix("setting:") {
            return self.settings.get(s).map(Cow::Borrowed);
        }
        if let Some(k) = name.strip_prefix("key:") {
            return self.keys.get(k).map(|w| Cow::Owned(json!(w)));
        }
        if let Some((item, number)) = self.item {
            match name {
                "item" => return Some(Cow::Borrowed(item)),
                "index" => return Some(Cow::Owned(json!(number))),
                _ => {
                    if let Some(v) = inside(item, name) {
                        return Some(Cow::Borrowed(v));
                    }
                }
            }
        }
        if let Some(v) = self.values.get(name) {
            return Some(Cow::Borrowed(v));
        }
        let (first, rest) = name.split_once('.')?;
        inside(self.values.get(first)?, rest).map(Cow::Borrowed)
    }
    pub fn list(&self, name: &str) -> &'a [Value] {
        match self.get(name) {
            Some(Cow::Borrowed(Value::Array(a))) => a,
            _ => &[],
        }
    }
    /// A number that is written down, or the value of this name.
    pub fn number(&self, text: &str) -> Option<f64> {
        text.trim()
            .parse()
            .ok()
            .or_else(|| self.get(text).map(|v| number(&v)))
    }

    /// Words with {coins}, {health:0}, {time:time} or {key:jump} in them.
    pub fn words(&self, text: &str) -> String {
        if !text.contains('{') {
            return text.into();
        }
        let mut out = String::with_capacity(text.len() + 16);
        let mut rest = text;
        while let Some(i) = rest.find('{') {
            let Some(end) = rest[i..].find('}') else {
                break;
            };
            out.push_str(&rest[..i]);
            let inner = &rest[i + 1..i + end];
            match inner.rsplit_once(':').filter(|(_, f)| FORMATS.contains(f)) {
                Some((name, format)) => out.push_str(
                    &self
                        .get(name)
                        .map(|v| formed(&v, format))
                        .unwrap_or_default(),
                ),
                None => out.push_str(&self.get(inner).map(|v| plain(&v)).unwrap_or_default()),
            }
            rest = &rest[i + end + 1..];
        }
        out.push_str(rest);
        out
    }

    /// Whether a condition holds. Nothing to ask is always true.
    pub fn holds(&self, condition: &str) -> bool {
        condition.trim().is_empty()
            || condition
                .split(" or ")
                .any(|any| any.split(" and ").all(|one| self.one(one.trim())))
    }
    fn one(&self, c: &str) -> bool {
        let Some((name, sign, want)) = compared(c) else {
            return match c.strip_prefix('!') {
                Some(c) => !self.get(c).is_some_and(|v| truth(&v)),
                None => self.get(c).is_some_and(|v| truth(&v)),
            };
        };
        let have = self.get(name).unwrap_or(Cow::Owned(Value::Null));
        let want: Cow<Value> = match (
            want.parse::<f64>(),
            want.strip_prefix('"').and_then(|w| w.strip_suffix('"')),
        ) {
            (Ok(n), _) => Cow::Owned(json!(n)),
            (_, Some(w)) => Cow::Owned(json!(w)),
            _ if matches!(want, "true" | "false") => Cow::Owned(json!(want == "true")),
            _ => self.get(want).unwrap_or_else(|| Cow::Owned(json!(want))),
        };
        let order = match (&*have, &*want) {
            (Value::String(a), Value::String(b)) => a.partial_cmp(b),
            (Value::Null, Value::String(b)) => "".partial_cmp(b.as_str()),
            (a, b) => number(a).partial_cmp(&number(b)),
        };
        let Some(order) = order else { return false };
        match sign {
            "=" => order.is_eq(),
            "!=" => order.is_ne(),
            "<" => order.is_lt(),
            "<=" => order.is_le(),
            ">" => order.is_gt(),
            _ => order.is_ge(),
        }
    }
}

const FORMATS: [&str; 7] = ["0", "1", "2", "time", "percent", "upper", "count"];

fn inside<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, part| match v {
        Value::Object(o) => o.get(part),
        Value::Array(a) => a.get(part.parse::<usize>().ok()?.checked_sub(1)?),
        _ => None,
    })
}

fn compared(c: &str) -> Option<(&str, &str, &str)> {
    let at = c
        .find(['=', '<', '>'])
        .map(|i| if c[..i].ends_with('!') { i - 1 } else { i })?;
    let sign = ["!=", "<=", ">=", "==", "=", "<", ">"]
        .into_iter()
        .find(|s| c[at..].starts_with(s))?;
    Some((
        c[..at].trim(),
        if sign == "==" { "=" } else { sign },
        c[at + sign.len()..].trim(),
    ))
}

pub fn check_condition(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    for c in text.split(" or ").flat_map(|a| a.split(" and ")) {
        let c = c.trim();
        let name = match compared(c) {
            Some((name, _, want)) if !want.is_empty() => name,
            Some(_) => "",
            None => c.strip_prefix('!').unwrap_or(c),
        };
        if name.is_empty() || name.contains([' ', '(', ')', '!', '<', '>', '=', '"']) {
            return Err(format!(
                "'{text}' can't be read as a condition. Write has_key, !has_key, health < 30, mode = fight, or several with 'and' and 'or'"
            ));
        }
    }
    Ok(())
}

pub fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(_) => true,
    }
}

/// A list counts its entries.
pub fn number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::Bool(b) => *b as u8 as f64,
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        Value::Array(a) => a.len() as f64,
        _ => 0.0,
    }
}

/// As people write it: no needless zeros, and never more than two places.
pub fn plain(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(_) => {
            let n = (number(v) * 100.0).round() / 100.0;
            format!("{}", if n == 0.0 { 0.0 } else { n })
        }
        Value::Bool(b) => (if *b { "yes" } else { "no" }).into(),
        Value::Array(a) => a.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(o) => o.get("name").map(plain).unwrap_or_default(),
    }
}

fn formed(v: &Value, format: &str) -> String {
    let n = number(v);
    match format {
        "0" => format!("{n:.0}"),
        "1" => format!("{n:.1}"),
        "2" => format!("{n:.2}"),
        "percent" => format!("{:.0}%", n * 100.0),
        "count" => format!("{}", n as i64),
        "upper" => plain(v).to_uppercase(),
        _ => {
            let s = n.max(0.0) as u64;
            if s >= 3600 {
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            } else {
                format!("{}:{:02}", s / 60, s % 60)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_conditions() {
        let values: Values = serde_json::from_value(json!({
            "coins": 12.0, "health": 37.456, "time": 75, "boss": { "name": "Ash", "life": 0.5 }, "has_key": false, "mode": "fight", "bag": ["rope", "map"], "price": 10
        })).unwrap();
        let settings: Values = serde_json::from_value(json!({ "volume": 0.8 })).unwrap();
        let keys = BTreeMap::from([("jump".to_string(), "Space".to_string())]);
        let item = json!({ "name": "Lamp", "price": 30 });
        let k = Known {
            values: &values,
            settings: &settings,
            keys: &keys,
            item: None,
        };
        assert_eq!(
            k.words("{coins} of 20, {health:0}, {health}, {time:time}"),
            "12 of 20, 37, 37.46, 1:15"
        );
        assert_eq!(k.words("{boss.name} {boss.life:percent} {setting:volume:percent} [{key:jump}] {nothing}{bag.2} {bag:count} {open"), "Ash 50% 80% [Space] map 2 {open");
        for (c, want) in [
            ("", true),
            ("coins", true),
            ("has_key", false),
            ("!has_key", true),
            ("!nothing", true),
            ("coins >= 12", true),
            ("coins<12", false),
            ("mode = fight", true),
            ("mode != fight", false),
            ("coins >= price", true),
            ("has_key or coins > 3", true),
            ("has_key and coins > 3", false),
            ("bag = 2", true),
            ("boss.life < 1", true),
            ("nothing = 0", true),
            ("mode = \"fight\"", true),
            ("has_key = false", true),
            ("setting:volume > 0.5", true),
        ] {
            check_condition(c).unwrap();
            assert_eq!(k.holds(c), want, "{c}");
        }
        for c in ["a b", "= 3", "coins >", "!"] {
            assert!(check_condition(c).is_err(), "{c}");
        }
        let k = Known {
            item: Some((&item, 3)),
            ..k
        };
        assert_eq!(k.words("{index}. {name} {price}"), "3. Lamp 30");
        assert!(!k.holds("coins >= price"));
    }
}

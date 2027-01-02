//! What the anime characters have from the library from the start, in place of animations that were made by hand.

use super::make::{Made, Recipe};
use super::{give, library};
use crate::assets::Model;
use std::sync::OnceLock;

/// Steps begin when the left foot comes down, so that walking goes over into running and sprinting.
/// `Stop` and `Start` have a way, which `rig/steps.rs` follows. The others with a way are for scripts: `o:animate("Vault", {go = true})`.
const USUAL: &[(&str, &str)] = &[
    ("Walk", r#"{"steps": 1.5}"#),
    ("Run", r#"{"steps": 5.0}"#),
    ("Sprint", r#"{"steps": 8.8}"#),
    ("Start", r#"{"motion": "Start to run", "from": 0.3, "to": 1.06}"#),
    ("Stop", r#"{"motion": "Stop from a run", "from": 1.5, "to": 3.4}"#),
    ("StopOther", r#"{"motion": "Stop from a run", "from": 1.5, "to": 3.4, "mirror": true}"#),
    ("TurnLeft", r#"{"motion": "Turn left", "from": 0.3, "to": 2.3, "pace": 1.25}"#),
    ("TurnRight", r#"{"motion": "Turn right", "from": 0.3, "to": 2.3, "pace": 1.25}"#),
    ("TurnBack", r#"{"motion": "Sprint and turn back", "from": 1.2, "to": 3.1}"#),
    ("Vault", r#"{"motion": "Vault"}"#),
];

fn all() -> &'static [(&'static str, Made)] {
    static ALL: OnceLock<Vec<(&'static str, Made)>> = OnceLock::new();
    ALL.get_or_init(|| USUAL.iter().filter_map(|(call, text)| {
        let r: Recipe = serde_json::from_str(text).ok()?;
        let made = r.make(&|n| library::find(n).map(library::clip).ok_or_else(|| format!("there is no motion called '{n}'"))).ok()?;
        Some((*call, made))
    }).collect())
}

pub fn dress(model: &mut Model) {
    give::teach_all(model, all().iter().map(|(n, m)| (*n, m))).ok();
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_usual_ones_can_be_made() {
        assert_eq!(super::all().len(), super::USUAL.len());
    }
}

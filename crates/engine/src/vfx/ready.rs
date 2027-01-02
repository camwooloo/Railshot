//! Effects that come with the engine. A file of the same name in the project's `effects` folder replaces one.

use super::Effect;
use std::sync::{Arc, LazyLock};

const FILES: [(&str, &str); 60] = [
    ("campfire", include_str!("ready/campfire.json")),
    ("torch", include_str!("ready/torch.json")),
    ("candle", include_str!("ready/candle.json")),
    ("smoke-column", include_str!("ready/smoke-column.json")),
    ("steam", include_str!("ready/steam.json")),
    ("dust-wind", include_str!("ready/dust-wind.json")),
    ("explosion", include_str!("ready/explosion.json")),
    ("small-blast", include_str!("ready/small-blast.json")),
    ("fireworks", include_str!("ready/fireworks.json")),
    ("hit-sparks", include_str!("ready/hit-sparks.json")),
    ("sword-slash", include_str!("ready/sword-slash.json")),
    ("magic-circle", include_str!("ready/magic-circle.json")),
    ("healing", include_str!("ready/healing.json")),
    ("portal", include_str!("ready/portal.json")),
    (
        "lightning-strike",
        include_str!("ready/lightning-strike.json"),
    ),
    ("electric-arc", include_str!("ready/electric-arc.json")),
    ("beam", include_str!("ready/beam.json")),
    ("ice-burst", include_str!("ready/ice-burst.json")),
    ("poison-cloud", include_str!("ready/poison-cloud.json")),
    ("fireflies", include_str!("ready/fireflies.json")),
    ("falling-leaves", include_str!("ready/falling-leaves.json")),
    ("blossoms", include_str!("ready/blossoms.json")),
    ("snow-flurry", include_str!("ready/snow-flurry.json")),
    ("fountain", include_str!("ready/fountain.json")),
    ("splash", include_str!("ready/splash.json")),
    ("landing-dust", include_str!("ready/landing-dust.json")),
    ("coin-sparkle", include_str!("ready/coin-sparkle.json")),
    ("level-up", include_str!("ready/level-up.json")),
    ("teleport", include_str!("ready/teleport.json")),
    ("black-hole", include_str!("ready/black-hole.json")),
    ("bubbles", include_str!("ready/bubbles.json")),
    ("hearts", include_str!("ready/hearts.json")),
    ("shockwave", include_str!("ready/shockwave.json")),
    (
        "magic-missile-trail",
        include_str!("ready/magic-missile-trail.json"),
    ),
    ("embers", include_str!("ready/embers.json")),
    ("waterfall-mist", include_str!("ready/waterfall-mist.json")),
    ("muzzle-flash", include_str!("ready/muzzle-flash.json")),
    ("bullet-impact", include_str!("ready/bullet-impact.json")),
    ("bullet-tracer", include_str!("ready/bullet-tracer.json")),
    ("smoke-screen", include_str!("ready/smoke-screen.json")),
    ("flash-burst", include_str!("ready/flash-burst.json")),
    ("orrery-burst", include_str!("ready/orrery-burst.json")),
    ("orrery-flash", include_str!("ready/orrery-flash.json")),
    ("orrery-tracer", include_str!("ready/orrery-tracer.json")),
    (
        "orrery-collapse",
        include_str!("ready/orrery-collapse.json"),
    ),
    (
        "ember-vein-burst",
        include_str!("ready/ember-vein-burst.json"),
    ),
    (
        "ember-vein-flash",
        include_str!("ready/ember-vein-flash.json"),
    ),
    (
        "ember-vein-tracer",
        include_str!("ready/ember-vein-tracer.json"),
    ),
    (
        "paper-crane-burst",
        include_str!("ready/paper-crane-burst.json"),
    ),
    (
        "paper-crane-flash",
        include_str!("ready/paper-crane-flash.json"),
    ),
    (
        "paper-crane-tracer",
        include_str!("ready/paper-crane-tracer.json"),
    ),
    (
        "storm-coil-burst",
        include_str!("ready/storm-coil-burst.json"),
    ),
    (
        "storm-coil-flash",
        include_str!("ready/storm-coil-flash.json"),
    ),
    (
        "storm-coil-tracer",
        include_str!("ready/storm-coil-tracer.json"),
    ),
    (
        "jade-serpent-burst",
        include_str!("ready/jade-serpent-burst.json"),
    ),
    (
        "jade-serpent-flash",
        include_str!("ready/jade-serpent-flash.json"),
    ),
    (
        "jade-serpent-tracer",
        include_str!("ready/jade-serpent-tracer.json"),
    ),
    (
        "frost-bloom-burst",
        include_str!("ready/frost-bloom-burst.json"),
    ),
    (
        "frost-bloom-flash",
        include_str!("ready/frost-bloom-flash.json"),
    ),
    (
        "frost-bloom-tracer",
        include_str!("ready/frost-bloom-tracer.json"),
    ),
];

static ALL: LazyLock<Vec<(&'static str, Arc<Effect>)>> = LazyLock::new(|| {
    FILES
        .iter()
        .filter_map(|(n, text)| Some((*n, Arc::new(Effect::read(text).ok()?))))
        .collect()
});

pub fn get(name: &str) -> Option<Arc<Effect>> {
    ALL.iter().find(|(n, _)| *n == name).map(|(_, e)| e.clone())
}

pub fn names() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(n, _)| *n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_them_work() {
        for (name, text) in FILES {
            let e = Effect::read(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!e.about.is_empty() && !e.layers.is_empty(), "{name}");
            assert!(e.cost().part() < 1.0, "{name} is too heavy: {:?}", e.cost());
            assert!(
                e.sound.is_empty()
                    || crate::sound::info(&e.sound).is_some()
                    || crate::studio::ready(&e.sound).is_some(),
                "{name} has a sound that doesn't exist"
            );
            let (mid, radius) = e.bounds();
            assert!(
                mid.is_finite() && radius.is_finite() && radius < 40.0,
                "{name} reaches too far: {radius}"
            );
            // Something can be seen of it soon.
            let seen = [0.03, 0.3].iter().any(|t| {
                e.layers
                    .iter()
                    .any(|l| l.runs(&e, *t, f32::INFINITY).iter().any(|r| r.count > 0))
            });
            assert!(seen, "{name} begins too late");
            assert!(e.layers.iter().all(|l| l.name != "Layer"), "{name}");
        }
    }
}

//! Scripts that come with the engine, for what most games need. They work by name like a project's own,
//! and a file with the same name in the project's `scripts` folder takes their place.

pub struct Ready {
    pub name: &'static str,
    pub source: &'static str,
}

macro_rules! ready {
    ($($name:literal),*) => { &[$(Ready { name: $name, source: include_str!(concat!("ready/", $name, ".luau")) }),*] };
}

pub const ALL: &[Ready] = ready!("rules", "coin", "heart", "key", "door", "spring", "mover", "spinner", "crumble", "checkpoint", "goal", "hazard", "foe", "talk", "spell", "topple");

impl Ready {
    /// The comment at the top of the script: what it does and its settings.
    pub fn about(&self) -> String {
        self.source.lines().map_while(|l| l.strip_prefix("-- ")).collect::<Vec<_>>().join(" ")
    }
}

pub fn find(name: &str) -> Option<&'static Ready> {
    ALL.iter().find(|r| r.name == name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_are_explained_and_can_be_read() {
        for r in super::ALL {
            assert!(r.about().len() > 30, "{}", r.name);
            crate::script::check(r.name, r.source).unwrap();
        }
    }
}

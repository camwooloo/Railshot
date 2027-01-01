//! The version of what each file read from the game holds: data_versions.txt, which the extractor reads too.
use crate::text::Reader;
use std::path::Path;
use std::sync::LazyLock;

pub struct DataVersions {
    lines: Vec<(String, i32)>,
}

/// "*" is any name, inside one folder.
fn fits(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => {
            let end = name.iter().position(|c| *c == b'/').unwrap_or(name.len());
            (0..=end).any(|k| fits(rest, &name[k..]))
        }
        Some((c, rest)) => name.first() == Some(c) && fits(rest, &name[1..]),
    }
}

impl DataVersions {
    pub fn new(text: &str) -> Self {
        let lines = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut words = Reader::new(l);
                let name = words.word().filter(|n| *n != "extractor")?;
                Some((name.into(), words.i32()?))
            })
            .collect();
        Self { lines }
    }

    /// The one this program was built with.
    pub fn current() -> &'static DataVersions {
        static OURS: LazyLock<DataVersions> =
            LazyLock::new(|| DataVersions::new(include_str!("../../data_versions.txt")));
        &OURS
    }

    /// `name`: inside the data folder, with "/". The sum of the lines it fits; 0 for a file that is never read again.
    pub fn of(&self, name: &str) -> i32 {
        self.lines
            .iter()
            .filter(|(pattern, _)| fits(pattern.as_bytes(), name.as_bytes()))
            .map(|(_, number)| number)
            .sum()
    }

    /// 1 when nothing says it.
    pub fn made_with(file: &Path) -> i32 {
        let mut name = file.as_os_str().to_owned();
        name.push(".version");
        std::fs::read_to_string(name)
            .ok()
            .and_then(|t| Reader::new(&t).i32())
            .unwrap_or(1)
    }

    /// It exists, and has a lower number.
    pub fn is_old(&self, data: &Path, name: &str) -> bool {
        let file = data.join(name);
        Self::made_with(&file) < self.of(name) && file.exists()
    }

    /// All of them but the skins, which are read as they are used.
    pub fn old(&self, data: &Path) -> Vec<String> {
        let mut r = Vec::new();
        for folder in [
            "",
            "hands/",
            "icons/",
            "agents/",
            "surfaces/",
            "banners/",
            "voices/",
        ] {
            let Ok(files) = std::fs::read_dir(data.join(folder)) else {
                continue;
            };
            for f in files.flatten().filter(|f| f.path().is_file()) {
                let name = format!("{folder}{}", f.file_name().to_string_lossy());
                // what an enemy says is read with the rest of the agent
                if !name.contains(".enemy.") && self.is_old(data, &name) {
                    r.push(name);
                }
            }
        }
        r.sort();
        r
    }
}

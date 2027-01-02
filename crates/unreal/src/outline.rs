//! A game's C++ as far as its program tells: which types there are, what they are built on, their variables, and the functions
//! that the engine knows. What the functions do isn't in there, because that was turned into machine code.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::sync::LazyLock;

use crate::script::{marks, setting_marks};
use crate::types::{Declared, Form, Setting};

static ENGINE: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("modules.txt").split_whitespace().collect());

/// Does a module come with Unreal Engine? Plugins from elsewhere count as the game's own.
pub fn of_engine(module: &str) -> bool {
    ENGINE.contains(module)
}

/// The game's own modules, with what is declared in each.
pub fn own(all: &[Declared]) -> BTreeMap<&str, Vec<&Declared>> {
    let mut out: BTreeMap<&str, Vec<&Declared>> = BTreeMap::new();
    for d in all.iter().filter(|d| !d.module.is_empty() && !of_engine(&d.module)) {
        out.entry(&d.module).or_default().push(d);
    }
    out
}

/// One module, written like a header file.
pub fn outline(module: &str, all: &[&Declared]) -> String {
    let mut out = format!("// The C++ module {module}, as its program describes it. Only what Unreal knows about is in here.\n// What the functions do, and the values that constructors set, can't be told from the program.\n\n");
    let order = |d: &Declared| match d.form {
        Form::Enum => 0,
        Form::Struct => 1,
        Form::Class => 2,
    };
    let mut all = all.to_vec();
    all.sort_by(|a, b| (order(a), &a.name).cmp(&(order(b), &b.name)));
    for d in all {
        let parent = d.parent.as_ref().map(|p| format!(" : {p}")).unwrap_or_default();
        match d.form {
            Form::Enum => {
                let values: Vec<String> = d.values.iter().filter(|v| !v.1.ends_with("_MAX")).map(|(n, t)| format!("{t} = {n}")).collect();
                let _ = writeln!(out, "enum {} {{ {} }};\n", d.name, values.join(", "));
                continue;
            }
            Form::Struct => drop(writeln!(out, "struct {}{parent}\n{{", d.name)),
            Form::Class => drop(writeln!(out, "class {}{parent}\n{{", d.name)),
        }
        for s in &d.settings {
            let many = if s.count > 1 { format!("[{}]", s.count) } else { String::new() };
            let _ = writeln!(out, "    {} {}{many};{}", s.kind, s.name, comment(setting_marks(s.flags, s.notify.as_deref())));
        }
        if !d.settings.is_empty() && !d.functions.is_empty() {
            out.push('\n');
        }
        for f in &d.functions {
            let gives = f.takes.iter().find(|s| s.flags & 0x400 != 0).map_or("void", |s| &s.kind);
            let takes: Vec<String> = f.takes.iter().filter(|s| s.flags & 0x400 == 0).map(takes).collect();
            let mut words: Vec<&str> = marks(f.flags);
            if f.flags & 0x800_0000 != 0 {
                words.push(if f.flags & 0x400 != 0 { "Blueprints can replace it" } else { "Blueprints fill it in" });
            }
            let words = if words.is_empty() { String::new() } else { format!("  [{}]", words.join(", ")) };
            let _ = writeln!(out, "    {gives} {}({});{}", f.name, takes.join(", "), comment(words));
        }
        let _ = writeln!(out, "}};\n");
    }
    out
}

fn takes(s: &Setting) -> String {
    let (fixed, out) = (s.flags & 0x2 != 0, s.flags & 0x100 != 0);
    format!("{}{}{} {}", if fixed { "const " } else { "" }, s.kind, if out { "&" } else { "" }, s.name)
}
fn comment(marks: String) -> String {
    let t = marks.trim().trim_start_matches('[').trim_end_matches(']');
    if t.is_empty() { String::new() } else { format!(" // {t}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Function;

    #[test]
    fn a_class_is_written_like_a_header() {
        let s = |name: &str, kind: &str, flags| Setting { name: name.into(), kind: kind.into(), count: 1, flags, notify: None };
        let mut health = s("Health", "float", 0x20);
        health.notify = Some("OnRep_Health".into());
        let door = Declared {
            form: Form::Class,
            name: "ADoor".into(),
            module: "MyGame".into(),
            parent: Some("AActor".into()),
            settings: vec![health],
            functions: vec![Function { name: "Open".into(), flags: 0x20_0080, takes: vec![s("Who", "APawn*", 0x80), s("ReturnValue", "bool", 0x580)] }],
            values: vec![],
        };
        let engine = Declared { module: "Engine".into(), ..door.clone() };
        let all = [door, engine];
        let own = own(&all);
        assert_eq!(own.keys().collect::<Vec<_>>(), [&"MyGame"]);
        let text = outline("MyGame", &own["MyGame"]);
        assert!(text.contains("class ADoor : AActor\n{\n    float Health; // sent to other players, calls OnRep_Health when it arrives\n\n    bool Open(APawn* Who); // runs on the server, reliable\n};"), "{text}");
    }
}

//! Every file in `installer/notes` becomes part of the program, so that nobody has to keep a list of them.

use std::fmt::Write;

fn main() {
    let folder = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../installer/notes");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut all = String::from("&[\n");
    for f in std::fs::read_dir(&folder).expect("installer/notes is missing").flatten() {
        let name = f.file_name().into_string().unwrap();
        if let Some(version) = name.strip_prefix('v').and_then(|n| n.strip_suffix(".md")) {
            let path = f.path().canonicalize().unwrap();
            writeln!(all, "({version:?}, include_str!({path:?})),").unwrap();
        }
    }
    all.push(']');
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("notes.rs"), all).unwrap();
}

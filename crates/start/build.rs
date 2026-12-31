//! Puts the icon and the name into the Windows program.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/logo/railshot.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut about = winresource::WindowsResource::new();
        about.set_icon_with_id("../../assets/logo/railshot.ico", "1");
        about.set("ProductName", "Railshot").set("FileDescription", "Railshot");
        about.compile().expect("the program's icon could not be added");
    }
}

//! Puts the icon and the name into the Windows program, and NVIDIA's DLSS into builds that ask for it.

use std::path::{Path, PathBuf};

fn dlss() {
    println!("cargo:rerun-if-env-changed=DLSS_SDK");
    let help = "The \"dlss\" feature needs NVIDIA's DLSS SDK 310.7. Download it from https://github.com/NVIDIA/DLSS and set DLSS_SDK to its folder";
    let sdk = PathBuf::from(std::env::var_os("DLSS_SDK").expect(help));
    let (code, library) = (
        sdk.join("lib/Windows_x86_64/x64"),
        sdk.join("lib/Windows_x86_64/rel/nvngx_dlss.dll"),
    );
    assert!(
        code.join("nvsdk_ngx_d.lib").is_file() && library.is_file(),
        "{help}. There is no SDK in {}",
        sdk.display()
    );
    println!("cargo:rustc-link-search=native={}", code.display());
    println!("cargo:rustc-link-lib=static=nvsdk_ngx_d");
    println!("cargo:rerun-if-changed={}", library.display());
    // The program looks for it in its own folder, which is the one that holds "build".
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let folder = out
        .ancestors()
        .find(|p| p.ends_with("build"))
        .and_then(Path::parent)
        .expect("no folder for the program");
    std::fs::copy(&library, folder.join("nvngx_dlss.dll"))
        .expect("nvngx_dlss.dll could not be copied next to the program. Is the engine open?");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/logo/railshot.ico");
    if std::env::var_os("CARGO_FEATURE_DLSS").is_some() {
        dlss();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut about = winresource::WindowsResource::new();
        about.set_icon_with_id("../../assets/logo/railshot.ico", "1");
        about
            .set("ProductName", "Railshot")
            .set("FileDescription", "Railshot");
        about
            .compile()
            .expect("the program's icon could not be added");
    }
}

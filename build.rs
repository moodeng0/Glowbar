//! Puts the helper and the logo into Glowbar.exe.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-env-changed=GLOWBAR_HELPER");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/logo.ico");

    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let helper = std::env::var("GLOWBAR_HELPER").unwrap_or_else(|_| format!("{root}/target/release/helper.dll"));
    if !Path::new(&helper).exists() {
        panic!("The helper isn't there yet. Make it first: cargo build --release -p glowbar-helper");
    }
    println!("cargo:rerun-if-changed={helper}");
    println!("cargo:rustc-env=GLOWBAR_HELPER={helper}");

    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("VERSION_NUMBERS={},0", version.replace('.', ","));
    let text = format!("VERSION={version}");
    embed_resource::compile("assets/app.rc", [numbers.as_str(), text.as_str()]).manifest_required().unwrap();
}

//! Bakes in the pinned nightly toolchain (from the workspace `rust-toolchain.toml`) and the
//! target triple, so `tswift setup` knows what to install and which release bundle to fetch.
//! `TSWIFT_TOOLCHAIN` overrides the toolchain when building outside a checkout.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let toml = manifest.join("../../rust-toolchain.toml");
    println!("cargo:rerun-if-changed={}", toml.display());
    println!("cargo:rerun-if-env-changed=TSWIFT_TOOLCHAIN");
    let toolchain = std::env::var("TSWIFT_TOOLCHAIN").ok().filter(|s| !s.is_empty()).or_else(|| {
        let text = std::fs::read_to_string(&toml).ok()?;
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "channel").then(|| v.trim().trim_matches('"').to_string())
        })
    });
    let toolchain = toolchain.expect("cannot determine the pinned toolchain: set TSWIFT_TOOLCHAIN");
    println!("cargo:rustc-env=TSWIFT_TOOLCHAIN={toolchain}");
    println!("cargo:rustc-env=TSWIFT_TARGET={}", std::env::var("TARGET").expect("TARGET"));
}

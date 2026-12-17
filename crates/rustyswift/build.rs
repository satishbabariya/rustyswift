//! Bakes in the pinned nightly toolchain (from the workspace `rust-toolchain.toml`) and the
//! target triple, so `rustyswift setup` knows what to install and which release bundle to fetch.
//! `RUSTYSWIFT_TOOLCHAIN` overrides the toolchain when building outside a checkout.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let toml = manifest.join("../../rust-toolchain.toml");
    println!("cargo:rerun-if-changed={}", toml.display());
    println!("cargo:rerun-if-env-changed=RUSTYSWIFT_TOOLCHAIN");
    let toolchain = std::env::var("RUSTYSWIFT_TOOLCHAIN").ok().filter(|s| !s.is_empty()).or_else(|| {
        let text = std::fs::read_to_string(&toml).ok()?;
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "channel").then(|| v.trim().trim_matches('"').to_string())
        })
    });
    let toolchain = toolchain.expect("cannot determine the pinned toolchain: set RUSTYSWIFT_TOOLCHAIN");
    println!("cargo:rustc-env=RUSTYSWIFT_TOOLCHAIN={toolchain}");
    println!("cargo:rustc-env=RUSTYSWIFT_TARGET={}", std::env::var("TARGET").expect("TARGET"));
}

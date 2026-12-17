//! 1. Embed rpaths so `rustyswiftc` finds `librustc_driver-*.so`: first `<exe>/../toolchain/lib`
//!    (an installed toolchain, where `rustyswift setup` links `toolchain` to the rustup sysroot),
//!    then the build toolchain's lib dir (a checkout). `rustyswift` also sets `LD_LIBRARY_PATH`.
//! 2. Compile the runtime crate (`rustyswift-rt`, no dependencies) with the *same* rustc into
//!    `OUT_DIR`, and bake that directory in as `RUSTYSWIFT_RT_BUILTIN_DIR`. User programs link
//!    against it with `--extern rustyswift_rt=…`; the rlib must come from the identical compiler.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let rustc = std::env::var("RUSTC").expect("RUSTC");
    let out = Command::new(&rustc).args(["--print", "sysroot"]).output().expect("rustc --print sysroot");
    let sysroot = String::from_utf8(out.stdout).expect("utf8 sysroot");
    let origin = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") { "@executable_path" } else { "$ORIGIN" };
    println!("cargo:rustc-link-arg=-Wl,-rpath,{origin}/../toolchain/lib");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}/lib", sysroot.trim());

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let rt_src = manifest.join("../rustyswift-rt/src");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("rt");
    std::fs::create_dir_all(&out_dir).expect("create rt out dir");
    let status = Command::new(&rustc)
        .args(["--edition", "2024", "--crate-type", "rlib", "--crate-name", "rustyswift_rt", "-C", "opt-level=2", "-C", "overflow-checks=on"])
        .arg("--out-dir")
        .arg(&out_dir)
        .arg(rt_src.join("lib.rs"))
        .status()
        .expect("run rustc for rustyswift-rt");
    assert!(status.success(), "building the rustyswift runtime failed");
    println!("cargo:rerun-if-changed={}", rt_src.display());
    println!("cargo:rustc-env=RUSTYSWIFT_RT_BUILTIN_DIR={}", out_dir.display());
}

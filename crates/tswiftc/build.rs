//! 1. Embed rpaths so `tswiftc` finds `librustc_driver-*.so`: first `<exe>/../toolchain/lib`
//!    (an installed toolchain, where `tswift setup` links `toolchain` to the rustup sysroot),
//!    then the build toolchain's lib dir (a checkout). `tswift` also sets `LD_LIBRARY_PATH`.
//! 2. Compile the runtime crate (`tswift-rt`, no dependencies) with the *same* rustc into
//!    `OUT_DIR`, and bake that directory in as `TSWIFT_RT_BUILTIN_DIR`. User programs link
//!    against it with `--extern tswift_rt=…`; the rlib must come from the identical compiler.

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
    let rt_src = manifest.join("../tswift-rt/src");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("rt");
    std::fs::create_dir_all(&out_dir).expect("create rt out dir");
    let status = Command::new(&rustc)
        .args(["--edition", "2024", "--crate-type", "rlib", "--crate-name", "tswift_rt", "-C", "opt-level=2", "-C", "overflow-checks=on"])
        .arg("--out-dir")
        .arg(&out_dir)
        .arg(rt_src.join("lib.rs"))
        .status()
        .expect("run rustc for tswift-rt");
    assert!(status.success(), "building the tswift runtime failed");
    println!("cargo:rerun-if-changed={}", rt_src.display());
    println!("cargo:rustc-env=TSWIFT_RT_BUILTIN_DIR={}", out_dir.display());
}

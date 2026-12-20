//! 1. Embed rpaths so `rustyswiftc` finds `librustc_driver-*.so`: first `<exe>/../toolchain/lib`
//!    (an installed toolchain, where `rustyswift setup` links `toolchain` to the rustup sysroot),
//!    then the build toolchain's lib dir (a checkout). `rustyswift` also sets `LD_LIBRARY_PATH`.
//! 2. Compile the runtime crate (`rustyswift-rt`, no dependencies) with the *same* rustc into
//!    `OUT_DIR`, and bake that directory in as `RUSTYSWIFT_RT_BUILTIN_DIR`. User programs link
//!    against it with `--extern rustyswift_rt=…`; the rlib must come from the identical compiler.
//!    It is only recompiled when its sources change. A second build with the `mt` feature (the
//!    threaded executor, `--threads N`) goes into its `mt/` subdirectory.
//! 3. Embed the RustySwift-written part of the standard library (`stdlib/*.swift`, the crate
//!    `rustyswift_core`) in the compiler, with a key that changes whenever the compiler, the
//!    runtime or those sources do (`RUSTYSWIFT_CORE_KEY`). `rustyswiftc` compiles the core with
//!    itself the first time a program needs it (`src/core.rs`); it cannot be built here, since the
//!    compiler that builds it is the one being built.

use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::process::Command;

/// FNV-1a: stable across Rust versions, unlike `DefaultHasher`.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
}

fn fnv() -> Fnv {
    Fnv(0xcbf2_9ce4_8422_2325)
}

/// The files under `dir` (recursively), sorted.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for e in entries {
        if e.is_dir() {
            files(&e, out);
        } else {
            out.push(e);
        }
    }
}

/// Hash every file under each of `dirs`: names (relative) and contents.
fn hash_dirs(h: &mut Fnv, dirs: &[&Path]) {
    for d in dirs {
        let mut fs = vec![];
        files(d, &mut fs);
        for f in fs {
            h.write(f.strip_prefix(d).unwrap_or(&f).to_string_lossy().as_bytes());
            h.write(&std::fs::read(&f).unwrap_or_default());
        }
    }
}

fn main() {
    let rustc = std::env::var("RUSTC").expect("RUSTC");
    let out = Command::new(&rustc).args(["--print", "sysroot"]).output().expect("rustc --print sysroot");
    let sysroot = String::from_utf8(out.stdout).expect("utf8 sysroot");
    let origin = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") { "@executable_path" } else { "$ORIGIN" };
    println!("cargo:rustc-link-arg=-Wl,-rpath,{origin}/../toolchain/lib");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}/lib", sysroot.trim());
    let version = Command::new(&rustc).arg("-vV").output().map(|o| o.stdout).unwrap_or_default();

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out_root = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));

    // 2. the runtime
    let rt_src = manifest.join("../rustyswift-rt/src");
    let out_dir = out_root.join("rt");
    std::fs::create_dir_all(&out_dir).expect("create rt out dir");
    let mut h = fnv();
    h.write(&version);
    hash_dirs(&mut h, &[&rt_src]);
    let rt_hash = format!("{:016x}", h.finish());
    // the default runtime, and in `mt/` the one with the threaded executor (`--threads N`)
    for (dir, features) in [(out_dir.clone(), &[][..]), (out_dir.join("mt"), &["--cfg", "feature=\"mt\""][..])] {
        std::fs::create_dir_all(&dir).expect("create rt out dir");
        let stamp = dir.join("librustyswift_rt.stamp");
        let fresh = dir.join("librustyswift_rt.rlib").is_file() && std::fs::read_to_string(&stamp).is_ok_and(|s| s == rt_hash);
        if !fresh {
            let status = Command::new(&rustc)
                .args(["--edition", "2024", "--crate-type", "rlib", "--crate-name", "rustyswift_rt", "-C", "opt-level=2", "-C", "overflow-checks=on"])
                .args(features)
                .arg("--out-dir")
                .arg(&dir)
                .arg(rt_src.join("lib.rs"))
                .status()
                .expect("run rustc for rustyswift-rt");
            assert!(status.success(), "building the rustyswift runtime failed");
            std::fs::write(&stamp, &rt_hash).expect("write the runtime stamp");
        }
    }
    println!("cargo:rerun-if-changed={}", rt_src.display());
    println!("cargo:rustc-env=RUSTYSWIFT_RT_BUILTIN_DIR={}", out_dir.display());

    // 3. the RustySwift-written core library
    let stdlib = manifest.join("../../stdlib");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&stdlib)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "swift")).collect())
        .unwrap_or_default();
    sources.sort();
    assert!(!sources.is_empty(), "no standard library sources in {}", stdlib.display());
    let mut table = String::from("/// The standard library's RustySwift sources (`stdlib/*.swift`): file name, text.\npub const SOURCES: &[(&str, &str)] = &[\n");
    for s in &sources {
        let name = s.file_name().unwrap().to_string_lossy();
        let path = s.canonicalize().unwrap_or_else(|_| s.clone());
        table.push_str(&format!("    ({name:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    table.push_str("];\n");
    std::fs::write(out_root.join("core_sources.rs"), table).expect("write core_sources.rs");
    // the key: everything that can change the compiled core
    let mut h = fnv();
    h.write(rt_hash.as_bytes());
    hash_dirs(&mut h, &[&stdlib, &manifest.join("src"), &manifest.join("../rustyswift-syntax/src")]);
    println!("cargo:rustc-env=RUSTYSWIFT_CORE_KEY={:016x}", h.finish());
    for d in [stdlib, manifest.join("src"), manifest.join("../rustyswift-syntax/src")] {
        println!("cargo:rerun-if-changed={}", d.display());
    }
}

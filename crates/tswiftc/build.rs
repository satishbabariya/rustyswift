fn main() {
    // Embed an rpath to the toolchain's lib dir so the binary finds librustc_driver-*.so
    let out = std::process::Command::new(std::env::var("RUSTC").unwrap())
        .args(["--print", "sysroot"]).output().unwrap();
    let sysroot = String::from_utf8(out.stdout).unwrap();
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}/lib", sysroot.trim());
}

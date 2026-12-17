//! libFuzzer target: `rustyswift_syntax::parse_file` must never panic, overflow the stack or hang.
//! Usage: see `fuzz/Cargo.toml`.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(src) = std::str::from_utf8(data) {
        let (file, diags) = rustyswift_syntax::parse_file(src);
        std::hint::black_box((file, diags));
    }
});

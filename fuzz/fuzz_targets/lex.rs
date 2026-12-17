//! libFuzzer target: `rustyswift_syntax::lexer::lex` must never panic, overflow the stack or hang.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(src) = std::str::from_utf8(data) {
        let (tokens, diags) = rustyswift_syntax::lexer::lex(src);
        std::hint::black_box((tokens, diags));
    }
});

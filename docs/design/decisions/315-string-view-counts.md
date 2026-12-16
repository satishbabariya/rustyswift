# Counting a string's views in place (#315)

`s.utf8`, `s.utf16` and `s.unicodeScalars` are arrays built by the runtime (`Vec<u8>`,
`Vec<u16>`, `Vec<char>`). So `s.utf8.count` copied the whole string just to count it, and a loop
that checks a growing buffer's size (`if report.utf8.count > limit`) was quadratic.

`X.utf8.count`, `X.utf16.count` and `X.unicodeScalars.count`, with `X` a `String`, now lower to
the runtime methods `ts_utf8_count` (the byte length), `ts_utf16_count` and
`ts_unicodeScalars_count`. These count without allocating. The other uses of the views are
unchanged.

Interpolation benchmark (`tests/bench`): 0.60 s → 0.20 s; the Rust baseline is 0.16 s.

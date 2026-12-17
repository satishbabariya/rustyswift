# #427: the Foundation-style layer is removed

**Decision.** The deprecated Foundation-style string APIs
([427-foundation-deprecation.md](427-foundation-deprecation.md)) are removed, now that no test,
app, example or doc uses them: `rustyswift_rt::foundation` (`CharacterSet`, `FoundationString`,
`ts_format`), `components(separatedBy:)` and `replacingOccurrences(of:with:)` in `SwiftString`,
`lower/foundation.rs`, their typing in `lower/tyenv.rs`, the `ts_format` diagnostic rewrite, the
two deprecation tests, and `reference/foundation.md`.

**What a program sees.** `String(format: "%.2f", x)` is an error, "`String(format:)` is Foundation
and is not available", with a note naming `"\(x, format: ".2")"` (`lower/format.rs`), because it
is the one API most Swift code reaches for. The other names are ordinary unknown members, as for
any API RustySwift does not have. The replacement table moved to
[Coming from Foundation](../../book/reference/strings.md#coming-from-foundation).

**Kept.** The `// warning:` and `// not-warning:` lines of `tests/run.sh`, and the
"`@allow(deprecated)` on a declaration silences this warning inside it" note, apply to any
deprecation, including a program's own `@deprecated` items and Rust crates'; `deprecated_attr.swift` now tests them.

**Deviation from Swift.** None: these are not Swift standard-library APIs.

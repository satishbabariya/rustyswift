# #427: the Foundation-style layer is deprecated

**Decision.** Rust std is the standard library (#427,
[proposal](../proposals/rust-std-library.md)). The Foundation-style string APIs of
`rustyswift_rt::foundation` (#278) and the two Foundation methods in `SwiftString`
(`components(separatedBy:)`, `replacingOccurrences(of:with:)`) are deprecated, then removed.

**How.** Each runtime item carries `#[deprecated(note = "…")]`, and the note names the core Swift
or Rust std replacement. rustc's `deprecated` lint then warns at each use, at the span of the call,
member or type name. The lowering does nothing extra, and the lint fires only when the runtime
item is what a call resolves to, so a program's own `components(separatedBy:)` does not warn.
Deprecated items:

- the struct `CharacterSet`, so every mention warns, including `.whitespaces` in a
  `CharacterSet` position, which lowers to `::rustyswift_rt::CharacterSet::whitespaces`;
- `trimmingCharacters(in:)`, `capitalized`, `padding(toLength:withPad:startingAt:)` and
  `range(of:)` (`FoundationString`);
- `components(separatedBy:)` and `replacingOccurrences(of:with:)` (`SwiftString`);
- `ts_format`, the lowering of `String(format:)`.

The diagnostics layer already shows a mangled method as its Swift name
(`trimmingCharacters(in:)`). Two additions: `ts_format` is shown as "initializer
`String(format:)`" (`diagnostics/text.rs`), and rustc's "`#[warn(deprecated)]` on by default" note
becomes "`@allow(deprecated)` on a declaration silences this warning inside it"
(`diagnostics/mod.rs`). `@allow(deprecated)` is passed through to Rust as `#[allow(deprecated)]`,
and `-A deprecated` works for a whole program.

`tests/run.sh` gains `// warning: <text>` and `// not-warning: <text>` lines, checked against the
compiler's stderr. `foundation_strings.swift` checks each warning, and
`foundation_deprecated_allow.swift` checks `@allow(deprecated)`.

**Deviation from Swift.** None: these are not Swift standard-library APIs.

**Later.** The layer and these two tests were removed; see
[427-foundation-removal.md](427-foundation-removal.md).

# #427: string literals passed to `str` pattern methods are `&str`

**Decision.** A string literal passed to a Rust `str` method that takes a pattern or a `&str`
(`STR_PATTERN_METHODS` in `lower/expr.rs`: `split`, `rsplit`, `splitn`, `split_once`, `find`,
`rfind`, `matches`, `replace`, `replacen`, `trim_matches`, `starts_with`, `strip_prefix`, …) on a
receiver typed `String` (or of a type the lowering does not know, such as the `&str` of
`line.trim()`, when no type of the program declares a method of that name) lowers to a Rust `&str` literal, as a literal passed to a crate function
already does. `s.split(",")` no longer needs `borrow ","`. This is the first step of the design
for gap 5 of [rust-std-library.md](../proposals/rust-std-library.md) (a comment on #427).

**Rules.** Only calls whose arguments are all unlabeled: Swift's own members of these names have
labels (`split(separator:)`), and stay Swift's. A program method of the same name on `String` or
`StringProtocol` wins and keeps taking a `String`. For `trim_matches`, which needs a double-ended
pattern, a one-scalar literal is a `char` (`"-"` → `'-'`).

**Not covered.** A `String` variable still needs `borrow sep`; that needs the type-directed
second pass the comment on #427 describes.

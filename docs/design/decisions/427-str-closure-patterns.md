# #427: a closure over `Character`s is a Rust `str` pattern

**Decision.** A closure passed to a Rust `str` method that takes a pattern (`STR_PATTERN_METHODS`
in `lower/expr.rs`: `find`, `rfind`, `matches`, `trim_matches`, `trim_start_matches`,
`replace`, `splitn`, `split_terminator`, `starts_with`, `strip_prefix`, …) is a predicate over the
string's `Character`s: `s.find { $0.isNumber }`, `s.trim_matches { $0 == "," || $0.isWhitespace }`,
`s.replacen({ $0.isWhitespace }, "_", 3)`. This is gap 4 of
[rust-std-library.md](../proposals/rust-std-library.md).

**Why it failed.** Rust's `Pattern` is implemented for `F: FnMut(char) -> bool`, but `find<P:
Pattern>` gives rustc no signature for the closure, so a method call on its parameter
(`$0.isNumber`) stopped with `E0282` ("type annotations needed"). `$0 == ","` compiled, comparing
each `char` with a `String` it allocated. And a Swift program means a `Character`, whose
properties (`isNumber`, `isLetter`, `isWhitespace`) Rust's `char` does not have under those names.

**How.** Under the same rules as a literal pattern (unlabeled arguments, a `String` receiver or
one the lowering does not type, no program method of that name), a closure argument with no
parameter list or one parameter that is unannotated or `Character` is lowered with its parameter
typed `Character`, and wrapped: `::rustyswift_rt::char_pattern(|c| …)`. `char_pattern<F:
FnMut(Character) -> bool>` gives rustc the closure's signature through its bound and returns a
`CharPattern<F>`, which implements `FnMut(char) -> bool` (so it is a `Pattern`, double-ended for
`trim_matches`) by calling the closure with `Character::from_char(c)` (a copy of a few bytes, no
allocation). It is `Clone` when the closure is, as counting a `Matches` needs. The runtime enables
`unboxed_closures` and `fn_traits` for these two impls.

**Deviations.** Rust searches one Unicode scalar at a time, so the closure sees each scalar as
its own `Character`, never a multi-scalar cluster (`"e\u{301}"` is two calls). A closure over a
`Unicode.Scalar` (`{ (c: Unicode.Scalar) in … }`) is Rust's `char` already and is passed as it is.
`s.split { … }` with only a closure is Swift's `split(whereSeparator:)` (its omitted label), as in
Swift; Rust's predicate split is reached through `split_terminator`, `splitn`, `rsplit` or
`split_inclusive`.

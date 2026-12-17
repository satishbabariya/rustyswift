# #427: formatting with a width and precision: `"\(x, format: ".2")"`

**Decision.** The replacement for `String(format:)` is Rust's formatting, spelled in Swift:
`String(x, format: ".2")`, and inside a string, `"\(x, format: ".2")"`. The format is Rust's
format spec, the part after `:` in `{:>8.2}`. Swift's own precedent is an interpolation with extra
arguments (`appendInterpolation(_:format:)` overloads) and `String(_:radix:)`; Rust's spec is the
one std implements, so no runtime formatter is needed (the deprecated `ts_format` was one).

**Parsing.** `parse_interpolation` accepts `expr, format: expr` and builds the call
`String(expr, format: expr)`, so the AST and every walker are unchanged.

**Lowering** (`lower/format.rs`, from the `String(…)` initializer case in `lower/expr.rs`):
`{ let __f = &x; ::std::format!("{:SPEC}", __f) }`. The spec must be a string literal without
braces (a RustySwift error otherwise); rustc checks the rest ("unknown format trait `q`", pointing
into the literal). The value is formatted with `Display`, so a `Double` without precision prints as
Rust does (`1`, not `1.0`), and an optional cannot be formatted.

The deprecation notes of `String(format:)` and `padding(toLength:withPad:startingAt:)` now name this.

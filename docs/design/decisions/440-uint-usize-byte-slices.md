# #440: `UInt` is `usize`; byte slices are explicit

**Problem.** `UInt` was `u64`. Rust std's lengths, indices, capacities and counts are `usize`
(`s.len()`, `xs.chunks(n)`, `sync_channel(n)`), so a program had to convert every one
(`chunk.try_into().unwrap()`), and a mismatch read "expected `UInt`, found `UInt`" because both
`u64` and `usize` printed as `UInt`. #445 then let a `usize` range slice a `String` by bytes
while an `Int` range sliced by characters. Once `UInt` is `usize`, `s[r]` would change meaning
with the integer type of `r`.

**Decision.**

- `UInt` is Rust's `usize`: word-sized, as Swift's `UInt` is. `UInt64` stays `u64` and `Int`
  stays `i64`. `UInt.max` is `usize::MAX`; `type(of:)`, `describe` and class type names say
  `UInt` for `usize` and `UInt64` for `u64`.
- Diagnostics name `usize` `UInt` and `u64` `UInt64`; `isize`, which has no Swift name, prints
  as `isize`. A mismatch now reads "expected `UInt`, found `UInt64`".
- Integer literals. An argument of a Rust method is already lowered without a type suffix, so
  rustc gives it the parameter's type (`xs.chunks(2)`). An argument of a Rust function keeps
  its `i64` suffix, so `Mutex.new(0)` and `std.cmp.max(3, 9)` stay `Int`, except for the std
  functions whose integer parameter has a fixed non-`Int` type (`STD_INT_PARAM_FNS` in
  `lower/expr.rs`: `exit`, `sync_channel`, `with_capacity`, `from_millis`, …). There a literal
  is unsuffixed and takes the parameter's type. The lowering knows only the function's name,
  not its signature, so the list is by name.
- Byte slices are explicit (replaces #445's `usize`-range subscripts). Every integer range on a
  `String` counts characters. `s[bytes: r]` slices by byte offsets: it lowers to
  `::rustyswift_rt::ts_byte_slice(&s, r)`, with `r` typed `Range<UInt>` (or `RangeFrom`, …), so
  literal bounds are `usize`. An offset outside the string or inside a character traps with
  "String byte offset is out of bounds or not on a character boundary". A `UInt` range without
  the label has no `SubscriptGet` impl, so it is a compile error, "cannot subscript a value of
  type `str` with an argument of type `RangeFrom<UInt>`", whose help points to `s[bytes: r]`.
  The `bytes:` form is taken only when the program declares no subscript labeled `bytes`.

**Deviations from Swift.** Swift has no `bytes:` subscript; it slices with `String.Index`
(`s.utf8.index(…)`). An integer literal passed to a Rust function outside the list is an `Int`.

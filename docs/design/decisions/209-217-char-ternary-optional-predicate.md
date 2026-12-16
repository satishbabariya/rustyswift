# Character ternaries and predicates over optionals (#209, #217)

- **`c ? "." : ch` (#209).** When a ternary has no expected type, one branch is a string literal,
  and the other branch is a non-literal of type `Character`, the literal is lowered as a
  `Character` (`Character::from`). This is the same literal-typing rule as `let c: Character = "."`.
  Two literal branches are still `String`. A `String` receiver also gives its closure
  parameters the `Character` type hint (`w.map { $0.isLetter ? $0 : " " }`), as an array
  receiver already gave its element type. This is a hint for the type environment only; the
  emitted closure parameters stay `_`.
- **`ys.contains { $0 == nil }` (#217).** `contains`, `firstIndex` and `lastIndex` give their
  first argument the receiver's element type (so `ys.contains(nil)` over `[Int?]` types `nil`, and
  `xs.contains(1)` over `[UInt8]` types the literal). A closure argument (the `where:` predicate) is no longer
  given that type. Before, the closure was wrapped in `Some(...)` as if it were an optional
  element.

No deviations from Swift.

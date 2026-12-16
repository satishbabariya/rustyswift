# `ArraySlice` keeps its base's indices (#103)

**Decision.** A runtime type `::tswift_rt::ArraySlice<T>` (`tswift-rt/src/slice.rs`): the
elements (an owned `Vec<T>`, copied out of the base) plus `start`, the base index of the first
element. Swift's `ArraySlice` shares indices with its base (`xs[2...].startIndex == 2`); tswift
slices now do too. They do not share storage: values have one owner, so a slice is a copy, as
reading `xs[r]` already was.

**Where slices come from.**
- `xs[r]` read as a value (`SubscriptGet<range> for [T]`, so also `Vec` and `[T; N]`), with
  every range kind;
- `dropFirst`, `dropLast`, `prefix(_:)`, `suffix(_:)` (and the arity renames) on a `Vec` or an
  `ArraySlice`, through the `SwiftSliceOps` trait. It is implemented for `Vec<T>` and
  `ArraySlice<T>`, not `[T]`, so method resolution finds it (at the `&Vec<T>` step) before the
  `SwiftSequence` methods of `[T]`, which keep returning `Vec` for arrays and strings alike;
- `slice[r]` (a slice of a slice, same indices).

**API.** `ArraySlice` derefs (and derefs mutably) to `Vec<T>`, so every Array method that does
not involve indices works unchanged. Inherent methods take precedence for the index-based ones:
`startIndex`, `endIndex`, `indices`, `index(after:)`, `index(before:)`, `firstIndex(of:/where:)`,
`lastIndex(of:/where:)`, `insert(_:at:)`, `remove(at:)`, `swapAt`, and `removeFirst`,
`removeFirst(_:)`, `popFirst`, which advance `startIndex` as in Swift. `Subscript`,
`SubscriptGet` and `SubscriptSet` take absolute indices and trap outside `indices`. It is
`IntoIterator` (`for x in xs[1...]`), `ToSwiftArray` (`Array(slice)` is 0-based), `==` compares
elements with another slice or an Array, it prints like an Array, and concatenates
(`slice + xs`, `xs + slice`, `xs[a..<b] = slice`).

**Compiler.** The type `ArraySlice<T>` lowers to `::tswift_rt::ArraySlice<T>`. The type
environment treats it as `[T]` (`norm_ty`), and still types a range subscript or `dropFirst` as
`[T]`: every lowering decision for an Array (method renames, literal typing, concatenation) is
right for a slice, and rustc sees the real type.

**Deviations.**
- A slice is a copy, O(n), where Swift's is O(1) and shares storage until written.
- `split`, `prefix(while:)` and `drop(while:)` return Arrays (indices from 0), not slices.
- Where the lowering spells a type it inferred (a hoisted top-level `let`, a lazy `static let`),
  a slice is spelled `[T]` and fails to compile; annotate `ArraySlice<T>` or use `Array(…)`.

# #138, #145: `Character` literals from collection context, `Range`/`ClosedRange`

## #138: `chars.firstIndex(of: "]")`, `groups["b"]`
**Decision.** A double-quoted literal is a `Character` wherever the type environment knows that
the context expects one. The fix makes the type environment know more collection types.

**Lowering.**
- `Array(x)` with one unlabeled argument is typed `[Element of x]` (`Array("abc")` is
  `[Character]`).
- A range subscript of an array (`chars[1...]`) is typed as an array of the same element. An
  `ArraySlice` already has the Array API in the type environment.
- `Dictionary(grouping: xs, by: { … })` is typed `[Key: [Element]]`, with the key type taken from
  the closure's result.
- In the runtime, `String(slice)` on an `ArraySlice<Character>` joins the characters
  (`CharacterSequence` for `ArraySlice`), as it does for `[Character]`.

## #145: `ClosedRange<Int>` as a type; `(v1...v2).contains(v)` for a `Comparable` struct
**Decision.**
- `Range<T>` and `ClosedRange<T>` name Rust's `std::ops::Range<T>` and `RangeInclusive<T>`.
- `contains(_:)` on a range compares with the bounds, as Swift's does; it does not iterate.
- A named range passed to a crate function is copied, because a Swift range is a plain value.

**Lowering.**
- The type environment types `a...b` as `ClosedRange<T>` and `a..<b` as `Range<T>`. `T` is the
  type of the operands; literal operands are `Int` (or `Double` with a float literal).
- `r.contains(x)` on a receiver typed `Range`/`ClosedRange` lowers to
  `::tswift_rt::ts_range_contains(&r, &x)`, which is `RangeBounds::contains` and needs only
  `PartialOrd`. The runtime's iterator-based `ts_contains`, which needs `Step`, is still used for
  other sequences.
- A place of range type passed for an owned parameter is `r.clone()`.

**Deviations.** None. `143_generic_bst` now gets past the range errors. It still fails on a
generic `T` moved into `out.append(x)` and then compared, which is #126.

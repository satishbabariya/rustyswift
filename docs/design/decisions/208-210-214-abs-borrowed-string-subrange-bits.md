# abs on borrowed values, String.removeSubrange, integer bit counts (#208, #210, #214)

- **`abs` on a borrowed value (#208).** `SwiftAbs` now has an associated `Output`, and
  `abs<T: SwiftAbs>(x: T) -> T::Output`. A blanket `impl SwiftAbs for &T` (for `T: Copy`)
  returns the referent's `Output`, so `abs($0)` on the `borrowing Int` parameters of a
  `sort(by:)`/`max(by:)` comparator yields an `Int`, as in Swift. Value impls keep
  `Output = Self`, so literal fallback (`abs(-7)` is an `Int`) is unchanged.
- **`String.removeSubrange(_:)` (#210)** is a `SwiftStringMut` method on any range of
  `String.Index` (character offsets), implemented as `replaceSubrange(r, with: "")`. Out-of-range
  bounds trap as `replaceSubrange` does.
- **`nonzeroBitCount`, `leadingZeroBitCount`, `trailingZeroBitCount` (#214)** are `SwiftInteger`
  methods on every integer type (Rust `count_ones`, `leading_zeros`, `trailing_zeros`), returning
  `Int`. The compiler already lowers an unknown property of a builtin type as a method call. For
  zero, `trailingZeroBitCount` is the bit width, as in Swift.

No deviations from Swift.

# Comparable on classes, and in hierarchies (#346)

A class could declare only one operator, `==`. A `static func <` was an error, and so was a
class in a hierarchy adopting `Comparable`. So class references could not be sorted with
`sort()`.

**Decision.** `<` follows the path of `==` (`346-class-equatable-hashable.md`):
- **Body.** The body of a `static func <` or a global `func <` on two values of the class becomes
  `C::ts_op_lt` (or `ts_op_lt`). It is recorded in `class_lts`.
- **`PartialOrd`.** `class_eq_impls` gives each class `PartialOrd` from the nearest `<` of its
  chain. The impl goes on the storage, and on `dyn C__Class` for a class with subclasses,
  generic classes included (with the generics #408 gives `PartialEq`).
  `partial_cmp` is `Less` if `a < b`, `Greater` if `b < a`, else `Equal`, the same order a
  struct's `<` gives. `Rc<C>` delegates to the storage, so `<`, `>`, `<=`, `>=`, `sort()`,
  `sorted()`, `min()` and `max()` work on references.
- **Mixed operands.** `dog < animal` lends both operands as the nearest common superclass, as
  `==` does.
- **Errors.**
  - `PartialOrd` extends `PartialEq`, so a class with a `<` needs an `==` in its chain. Without
    one it is an error. This is a deviation: Swift allows a lone `<` outside `Comparable`.
  - A `Comparable` class without a `<` is Swift's own error.
- **Across modules.** A library's public `<` is public. A global one is named `ts_op_lt_C`, and
  `extern_class_eqs` reads it with the `==`.
- **Markers.** A class in a hierarchy may also adopt `Identifiable` and `Sendable`, which lower
  to nothing (as for a class without subclasses).

Operators other than `==` and `<` on classes are still errors.

Tests: `tests/run/class_comparable`, `tests/fail/class_comparable_errors`.

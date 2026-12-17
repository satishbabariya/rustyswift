# Operator functions on classes (#346, #59)

A class could declare only `==` and `<`, and only as `PartialEq` and `PartialOrd` (#386, #410).
`static func +`, `prefix func -`, `+=` and a `<` outside `Comparable` were errors. A struct's
operator is Rust's `Add` on the struct. A class value is an `Rc<C>`, and the orphan rule forbids
`impl Add for Rc<C>`: both the trait and `Rc` are foreign.

**Decision.** Use a crate-local trait per operator, and call it where the operator is used.
- **Traits.** `__TsOp_add<R>` (`fn add(self, rhs: R) -> Self::Output`), `__TsOp_add_assign<R>`,
  `__TsOp_neg` and `__TsOp_lt<R>` (`-> bool`). They are emitted only for operators a class uses
  (`class_op_trait_items`). The traits are local, so they can be implemented for any type: the
  impls go on the operands' Rust types (`impl __TsOp_mul<f64> for Rc<V>`,
  `impl __TsOp_mul<Rc<V>> for f64`), from the same `operator_fn` that writes a struct's `impl Add`.
  The body function is unchanged (`V::ts_op_mul`).
- **Uses.** A binary, prefix or compound operator with a class operand lowers to
  `crate::__TsOp_add::add(a, b)` (`class_operator_call`). Trait dispatch picks the overload by
  the operand types, as rustc does for `Add`.
  - A named operand is copied, as for a struct's operator.
  - An operand of a subclass is lent as the class that declares the operator
    (`square.__self_Shape()`), because the impl is for `Rc<dyn Shape__Class>`.
  - A literal operand takes its type from the overloads whose class operands match
    (`3 * v` with `*` on `(V, Double)` and `(Double, V)`).
- **Function values.** An operator passed as a function value over class values
  (`sorted(by: <)`, `reduce(zero, +)`) becomes `{ $0 < $1 }`.
- **`<`.** A `<` keeps `PartialOrd` only for a `Comparable` class, where Swift already requires
  `==`. Any other `<` is an operator like `+`. This lifts the temporary requirement from #410
  that a class's `<` needs an `==`, and that deviation is gone.

**Not supported** (errors saying so):
- `w.m += x`, where `m` is a class value stored in a class's property. The compound operator
  needs `&mut` of the stored reference, which lives in a `Field`. Write `w.m = w.m + x`.
- An operator of another module's class. The client would have to call the library's trait,
  and the library's interface does not carry it yet.

Tests: `tests/run/class_operators`, `tests/fail/class_operator_errors`.

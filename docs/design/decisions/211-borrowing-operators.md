# #211 — `borrowing` operands of operator functions

**Decision.** An operator function's body becomes a static `ts_op_*` function with the Swift
parameter modes, so a `borrowing` operand is a `&V` parameter. The `std::ops` impl that forwards
to it (`impl Add<V> for V { fn add(self, rhs: V) … }`) passed its operands by value, which was a
type error. The forwarder now lends a borrowing operand (`V::ts_op_add(&self, &__rhs)`). For `==`
and `<`, the trait already holds `&V`, so it passes that reference instead of a clone.

Call sites are unchanged. A user operator already copies a named operand (`a + a` →
`a.clone() + a.clone()`), so operands are never consumed, which matches Swift.

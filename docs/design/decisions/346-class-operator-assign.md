# A compound operator on a class value stored in a class's property (#346)

#413 lowered `a += b` on a class value to `crate::__TsOp_add_assign::add_assign(&mut a, b)`.
That needs `&mut` of the stored reference. When `a` is a class's stored property (`w.m += x`),
the reference lives in a `Field` cell, which hands out no `&mut`, so #413 reported an error.

**Decision.** Get, apply and set, the way a change below a property with a setter is lowered
(#366, `writeback.rs`):
```text
{ let __h = x; let mut __v = w.m.clone(); __TsOp_add_assign::add_assign(&mut __v, __h); w.m = __v }
```
- **Order.** The target's indices and the right side are evaluated first (`hoist_indices`,
  then `__h`), before the property is read, as Swift begins the access after evaluating them.
- **Reuse.** `writeback_get` binds the copy. `writeback_set` stores it back through the ordinary
  assignment, so a `let` property and exclusivity are checked as for `w.m = v`.
- **Swift.** A `static func +=` on a class may replace the reference (`a = …`) or change the
  object in place. Both behave as in Swift: the property ends up holding whatever `a` holds.

Test: `tests/run/class_operator_assign`.

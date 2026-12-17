# #441: reading and assigning through a `Deref` value

**Decision.** Rust values that refer to another value (`MutexGuard<T>`, `RefMut<T>`, `Ref<T>`,
`Box<T>`, the `&mut V` that `entry(k).or_insert(v)` returns) have no Swift counterpart, and Swift
has no dereference operator. Method calls and field access already go through them by
autoderef. Two forms cover the rest:

1. `x.pointee` is Rust's `*x`. `pointee` is Swift's name for the value an
   `UnsafeMutablePointer` refers to. It is a property, not an operator, so it reads as Swift and
   composes with every assignment operator: `guard.pointee += 1`, `guard.pointee = 0`,
   `print(guard.pointee)`, `cell.borrow_mut().pointee.append(3)`.
2. Assigning to a call's result (`counts.entry(k).or_insert(0) += 1`,
   `cell.borrow_mut() += [4]`) assigns through the reference the call returns. A call is never a
   place in Swift, so this form has no other meaning.

`guard += 1` on the guard itself stays an error. The lowering does not know Rust types, so it
cannot tell a guard from an `Int` that a Rust method returned. rustc's E0368 for a guard-like type
(`…Guard<`, `RefMut<`, `Ref<`, `Box<`, `&mut`) gets a help line naming the fix:
`guard_.pointee += …`.

**Rejected.**
- An implicit deref whenever an operator does not apply: it needs the target's Rust type, which
  only rustc has. An autoref-specialization trick in the runtime would break type inference for
  integer literals.
- A `withValue { $0 += 1 }` helper: it is longer, it hides the plain assignment, and it does not
  fit `entry().or_insert()`.
- A prefix `*`: it is not Swift.

**Lowering.** `Lcx::is_deref_pointee` (`lower/expr.rs`): a `.pointee` member whose base is not a
type or a crate path. If the program declares its own `pointee` member, the base must also not be
a value of a program type or a generic one. Both `place` (assignment targets, `&mut` receivers)
and `member` (reads) lower it to `(*base)`. In the general and `+=`-on-array arms of assignment, a
`Call` target is lowered to `(*call)`.

**Deviation from Swift.** `pointee` also works on safe Rust reference types, and a call result
can be assigned to. Both are listed under "Additions" in `differences-from-swift.md`.

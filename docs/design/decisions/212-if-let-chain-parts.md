# #212 — `if let p = …, let a = p.address`

**Decision.** An optional binding whose initializer is a part (a member or subscript place) of a
name bound earlier in the *same* condition chain is copied (`p.address.clone()`). Moving it out
left `p` partly moved, and the body's rebinding of `p` (`Unref::new(p)`) then failed with "use of
partially moved value". This matches Swift: an `if let` binding is a copy.

A part of a binding from *outside* the chain is unchanged: it is moved or borrowed as before,
and there the existing rules already work.

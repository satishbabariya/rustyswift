# #117, #126, #127 — generic method results, borrowed search arguments, mixed catch clauses

## #117 — the type of a generic method call

**Decision.** `recv.m(args)` where `m<U>` mentions `U` in its result now has a known type:
the receiver's type arguments are substituted, and each method type parameter is bound from
an argument's type, or, for a closure argument of function type `(T) -> U`, from the closure's
result type given the (substituted) parameter types. Unbound parameters leave the type
unknown, as before.

**Effect.** Class properties read through the result (`r.map { … }.value`) lower as class
field reads instead of a struct field `clone()`.

## #126 — `contains` / `firstIndex(of:)` / `lastIndex(of:)` with a generic argument

**Decision.** A named argument whose type is a generic parameter is lent (`&x`): these runtime
methods take `Q: Borrow<Element>`. Swift's search methods never consume their argument;
concrete non-`Copy` types were already copied (`foreign_copy`).

## #127 — `catch E.case` mixed with `catch let e as T` / `catch is T`

**Decision.** When every clause is a catch-all, a case pattern of a named error type, or an
`as`/`is` clause on a crate type, the whole `do` uses the catch chain: each clause in order
downcasts the (untyped) error to its type with `Catch::<_, E>`, and what does not match falls
through to the next clause. `let e as E` binds the downcast value; `is E` is a wildcard.

**Lowering.** `match (&Catch::<_, E>::new(err)).ts_catch() { Ok(e) if cond => …, other => <next> }`.

**Deviations.** A `where` on an `as` clause reads the owned binding in place. Case patterns
whose type cannot be named (`catch .x` when several enums have `x`) still get the
"cannot mix" error, now pointing at writing `catch E.case`.

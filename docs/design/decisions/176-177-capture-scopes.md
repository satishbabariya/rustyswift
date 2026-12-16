# #176, #177 — scoped weak-capture shadowing; copying values that hold closures

## #176 — `if let s { }` after `[weak s]`

**Decision.** `scope_save`/`scope_restore` now also save the closure's table of weak/unowned
captures. An `if let s` (or any other scoped binding) that shadows a `[weak s]` capture makes
`s` the strong local only inside its scope; after it, `s` is the weak reference again.
`guard let s` still shadows it for the rest of the closure, as in Swift.

## #177 — a value holding a closure captured by a nested stored closure

**Decision.** Stored closures are shared `Rc<dyn Fn>` values, so a struct or enum with
function-typed stored properties or payloads now derives `Clone` (it still cannot derive
`Debug`). Nested closures copy such captures like any other value.

**Deviations.** A type holding an `any P` value (`Box<dyn P>`) is still not copyable; capturing
one in a nested stored closure is reported as not conforming to `Clone`.

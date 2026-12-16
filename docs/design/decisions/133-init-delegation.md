# #133 — `self.init(…)`, `self = v`, and enum initializers

**Decision.** An initializer that delegates (`self.init(…)`) or assigns
`self = v`, and every initializer declared on an enum, is lowered in
*value style*: the body builds the value in a local and returns it.

**Lowering.**

- The init gets `let mut __self_value: Self;` up front; `self` inside the
  body reads that local, and the implicit result is `__self_value` instead
  of a struct literal of the stored fields.
- `self.init(args)` becomes `__self_value = <construct Self with args>`,
  using the same overload resolution as `Self(args)`. A failable delegate
  becomes a `match` that returns `None` (or `Ok(None)` in a throwing
  failable init); a throwing delegate propagates with `?`.
- `self = v` is a plain assignment to `__self_value`.
- Rust's definite-initialisation check enforces Swift's rule that every
  path assigns `self` before use or return.
- A call `E(args)` on an enum with a matching user `init` constructs via
  `E::init__labels(args)`, like structs.

**Deviations.** Detection of delegation is syntactic over the init body.
A memberwise struct init that never touches `self` as a whole keeps the
field-by-field lowering. Classes are unchanged (they have their own init
model).

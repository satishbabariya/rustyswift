# The result type of `withTaskGroup` (#272)

The type environment gives `withTaskGroup` and `withThrowingTaskGroup` a type. A user function
with one of these names keeps its own type.

- **With `returning: T.self`:** `T`.
- **Otherwise:** the result type of the trailing closure's body, from `body_result_type`:
  - a closure with a declared return type gives that type;
  - a single-expression body gives the expression's type;
  - otherwise the statements are walked in order. Each local `let`/`var` is typed into a type
    overlay, from its annotation or its initializer, and the first `return` whose type is known
    gives the result.
- **Where the walk goes:** into loops, `do`/`catch` and `guard … else`. It does not go into
  nested closures, so an `addTask { … }` body's value does not count.

Before this, the call had no type. A member access on its value fell back to the name-based
guess, and a name that is a stored property somewhere (`Order.count`) became a field access:
`results.count` gave E0609. This is type inference only; the async lowering is unchanged.

# #131: the error type of a `do` body

## Decision

A `do` whose catch clauses are all catch-alls is typed when its body throws a single error type `E`. That holds when both of these are true:

- every plain `try` in the body covers at least one call to a crate function or method declared `throws(E)`, the same `E` for all of them, and covers no untyped-`throws` or `rethrows` call. A `try` covers its whole operand, as in `try parse(s) + 1`.
- the body has no `throw` statement outside closures.

A typed `do` uses the existing typed catch path, so its `Result<_, E>` keeps the error unboxed. The catch-all `error`, or a `catch let e`, is bound with type `E`. So `switch error { case .insufficient(let need): … }` resolves its implicit members and is exhaustive.

Otherwise the `do` catches `any Error`, as before.

## Deviations

This is narrower than Swift's inference. If the body throws `E` from its own `throw` statement, or calls a function whose callee is unknown (for example a closure value), the `do` falls back to `any Error`.

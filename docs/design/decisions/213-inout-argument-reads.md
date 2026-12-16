# #213 — an `inout` argument and a read of the same variable in one call

**Decision.** Swift evaluates every argument of a call before any `inout` access begins, so
`reverse(&a, 1, a.count - 1)` is legal. Rust evaluates `&mut a` first and keeps it borrowed while
the later arguments run. When a call has an `inout` argument rooted at variable `a`, any other
argument that reads `a` (and is not a closure) is hoisted:

    match (a.count - 1,) { (__arg0_2,) => reverse(&mut a, 1, __arg0_2) }

The `match` keeps any temporaries alive for the whole call, as call arguments are. Each call
lowered through the expression path has its own prelude, so nested calls hoist into their own
`match`.

**Deviation from Swift.** None visible. The hoisted arguments run before the earlier
non-hoisted ones, but they only read the variable, so the result is the same.

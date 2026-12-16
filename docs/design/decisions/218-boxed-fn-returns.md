# #218 — returning different closures from one function

**Decision.** A function whose declared result is a function type lowers to
`-> impl FnMut(A) -> R`, one opaque type. Swift lets each `return` hand back a different
closure, such as `return add(1)` in one branch and `return { $0 }` in another. When the body has
more than one `return`, each returned value is now `Box::new(v) as Box<dyn FnMut(A) -> R + '_>`.
That is one type, and it still implements `FnMut`, so callers and the `impl FnMut` signature do
not change. A body with a single `return` or a single expression is lowered as before, with no
allocation.

**Lifetimes.** As with a shared closure parameter (#163), the function's own type parameters get
a `'static` bound, because a boxed closure owns what it captured. The `'_` lets a method's
closure keep using the receiver's lifetime.

**Deviations from Swift.** None visible. The `return` sites are counted syntactically: closures
and nested functions are not counted, while `if`, `switch`, `guard`, loops and `do`/`catch`
are.

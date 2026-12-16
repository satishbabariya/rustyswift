# #163: closures that return closures, and stored closures as values

**Decision.** A stored closure (`Rc<dyn Fn>`) can run many times, so it must not give away what it
captures. A closure literal that is stored (boxed) and is created inside another closure copies its
captures from the enclosing closure. A stored closure named where another is stored is a second
reference to it (`Rc` clone), as Swift closures are reference values.

**Lowering.**
- A boxed closure literal created inside a closure body (`{ a in { b in f(a, b) } }`) captures
  copies: `{ let f = Clone::clone(&f); let a = Clone::clone(&a); move |b| … }`. Inside it, a read
  of a captured non-function value is `Clone::clone(&a)` (`FnCtx::clone_caps`).
- An `@escaping` function-typed parameter that a closure inside a closure reads is shared at
  function entry: `let f = ::tswift_rt::ts_shared_fn<N>(f);`. It is then an `Rc<dyn Fn>`, which
  each inner closure clones. The function's type parameters get a `'static` bound, as the shared
  closure owns what it holds.
- The arms of an argument for a generic `@escaping` parameter now run in the same order as for a
  non-generic one: a Rust closure value moves in, and a stored closure is wrapped in a `move`
  closure over a copy.
- The type environment types the name of a crate function used as a value (one non-generic,
  non-throwing function of that name) as its function type. It types a call of a call
  (`curry(add)(1)`) by the callee's function type.
- An identifier that names a stored closure, lowered against a stored function type (an array
  element, an annotated `let`), is `Clone::clone(&f)`.
- `xs.reduce(initial) { acc, f in … }` over an array of closures lowers the initial value as a
  stored closure. It passes the combining closure unboxed, with the expected type
  `(F, F) -> F`, so its result is stored through `ts_shared_fn<N>`.

**Deviations.** None in behaviour. The copies are `Clone` calls (for a `String`, a deep copy; for
an `Rc`, a count bump). A captured value whose type is not `Clone` (a struct holding a closure)
in a nested stored closure is a compile error.

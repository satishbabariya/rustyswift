# #215 — an initializer storing an `@escaping` closure parameter

**Decision.** Inside a method, a function-typed parameter is an `impl FnMut`. It is listed in
`FnCtx::fn_params`, so storing it (`self.f = f`, `handlers.append(f)`) wraps it with
`ts_shared_fn<N>` into the stored `Rc<dyn Fn>`. Struct, enum and class initializers did not
fill that list. `self.f = f` there tried to copy the `impl FnMut` as if it were already an
`Rc<dyn Fn>`, and failed with "expected `borrowing (Key) -> Value`, found
`borrowing (Key) -> Value`". Initializers now list their owned function-typed parameters too.

**Not covered.** A *generic struct* storing a closure over its type parameter
(`struct S<K> { let f: (K) -> Int }`) still needs `K: 'static`, which only classes add today.

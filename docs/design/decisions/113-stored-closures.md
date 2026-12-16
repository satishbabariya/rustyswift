# Closure values between parameter, return and stored forms (#113)

**Decision.** A closure keeps its two representations: an `impl FnMut` for function-typed
parameters and return values, and a shared `Rc<dyn Fn>` for one that is stored (variable,
property, array element, dictionary value, enum payload). The lowering now converts the first form
to the second wherever Swift stores a closure value, and gives `@escaping` a meaning.

**Lowering.**
- `@escaping` is kept on `Param::escaping`. An escaping function-typed parameter is
  `impl FnMut(A) -> R + 'static`. A closure literal passed for it is a `move` closure, and a Rust
  closure value (below) passed for it moves in as it is.
- A *Rust closure value* (`Lcx::impl_fn_value`) is a function-typed parameter, an unannotated local
  bound to a closure literal or to such a value (`FnCtx::impl_fns`), the name of a crate function,
  or a call of a crate function whose declared return type is a function type. Lowered against a
  stored function type (`Rc<dyn Fn>`, also inside `T?`), it becomes
  `::tswift_rt::ts_shared_fn<N>(v)` (runtime `shared_fn.rs`; N = 0…6 parameters). That function
  moves the closure into a `RefCell` and returns an `Rc<dyn Fn>` that calls it. A returned
  closure that changes its captures (`makeCounter`) keeps its state after it is stored, and a stored
  closure is shared, as in Swift.
- `sorted(by:)`, `sort(by:)`, `min(by:)` and `max(by:)` with a function value (not a literal or
  operator) get an adapter, because the runtime passes `&T`:
  `{ let mut __cmp = v; move |__a: &_, __b: &_| __cmp(Clone::clone(__a), Clone::clone(__b)) }`.
  A stored closure is cloned (an `Rc` bump). A Rust closure in a local is borrowed (`&mut v`), so it
  stays usable after the call.
- A stored closure (`Rc<dyn Fn>`) passed to an `@escaping` parameter is copied into a `move`
  closure: `{ let __f = Clone::clone(&v); move |__a0| __f(__a0) }`.
- A stored closure that a method reaches through implicit `self` (`staff.filter(filter)`) is wrapped
  as `{ filter($0) }`, like a local or a field.
- Generic `typealias`es expand in `norm_ty` (`Comparator<Int>` → `(Int, Int) -> Bool`). A
  function-type alias in parameter or return position is an `impl FnMut`, like the type it names.
  Struct fields typed by such an alias derive nothing (as for function types). The
  `type_alias_bounds` lint is allowed, because aliases carry the implicit `Clone` bounds.
- **Generic callees inferred from context.** For a call of a generic crate function whose expected
  type is known (`order: by { $0.age }` with `by<T, K>(…) -> Comparator<T>`), the type parameters
  that the return type binds are substituted into each closure argument's parameter type. The
  closure's parameters are then spelled out (`|__dollar0: Employee|`). Type parameters that the
  context does not bind stay `_` for rustc.

**Deviations.**
- Calling a shared closure while that same closure is running (direct recursion through a stored
  closure) traps with an exclusivity message. Swift allows it.

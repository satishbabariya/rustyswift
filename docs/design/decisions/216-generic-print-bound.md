# #216 — printing a value of a generic or associated type

**Decision.** Swift prints any value. In Rust, a generic `T` only has the methods its bounds
give it, so `print(x)` / `"\(x)"` with `x: T` found no `Describe` hook. tswift now adds an implied
bound to the function: `where T: ::tswift_rt::SwiftDescription`. Every printable std type and
every printable user struct, enum and class already implements that trait.

**How.**
- While a generic function (free, or a method's own type parameters) is lowered, each printed
  or interpolated expression is typed. If the type is rooted in one of the function's own
  parameters, it gets the bound. Rooted means `T`, `[T]`, `T?`, or the associated type
  `C.Item` of a requirement called on `c: C` (`c.item(at: i)`, `c.first`).
- A pre-pass over the free generic functions finds the parameters printed directly. It then
  follows calls that pass such a parameter on (`func twice<T>(_ x: T) { show(x) }`) to a
  fixpoint, so callers get the bound too.
- A parameter already constrained to `CustomStringConvertible` is left alone and still uses
  `Display`.

**Deviations from Swift.**
- A method of a generic type cannot print a value of the *type's* parameter yet. It needs
  `T: CustomStringConvertible`, as before, and the diagnostic says so.
- Propagation through callers covers free functions that pass a parameter on by name.
- A type that has no `SwiftDescription` impl cannot be passed to such a function. This is a
  struct with a function-typed field.

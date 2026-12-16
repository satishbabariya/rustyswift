# Printing a generic type's parameter; closure fields over it (#233, #234)

**Printing `T` in a method of `struct Box<T>` (#233).** This extends #216 to the parameters of
the enclosing type.

- While the inherent impl of a generic struct or enum is lowered,
  `Lcx::inherent_type_params` holds the type's parameters that have no `CustomStringConvertible`
  constraint.
- `func` adds those parameters to the method's `own` set, so a printed value rooted in one of them
  gives the method a `where T: ::tswift_rt::SwiftDescription` bound of its own. The bound is on the
  method, not on the impl, so `Box<SomeClosure>` keeps its other methods.
- A syntactic pre-pass, `describe::describe_methods`, finds the methods that print a stored
  property or a parameter rooted in `T`. It then iterates to a fixpoint over the methods that call
  them (`show()`, `self.show()`), so a caller gets the same bound.

**Not covered.** Implementations of protocol requirements cannot add bounds: a Rust trait impl
method cannot be stricter than the trait. `description` is also excluded, because the generated
`Display`/`SwiftDescription` impls call it. Both still need `T: CustomStringConvertible`, and
the #216 diagnostic says so. A method that calls only a typed-detected printer, one the syntactic
pre-pass did not find, does not inherit the bound.

**Closure field over the struct's parameter (#234).** In the memberwise initializer, a
function-typed field that mentions the struct's parameters (`f: (K) -> Int`) is now lowered
against the field type with the parameters substituted. The substitutes are the explicit
arguments (`S<String>(f:)`) or `_`. The closure is therefore wrapped as a stored closure
(`Rc<dyn Fn>`), and rustc infers `K` from an annotated closure (`S(f: { (x: Int) in … })`).

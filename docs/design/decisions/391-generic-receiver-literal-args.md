# Literal arguments typed by the receiver's type arguments (#391)

`Box<Double>(value: 1)`, `bx.put(4)` on a `Box<Double>`, `Box<String?>(value: "a")` and
`Box<Double>.make(1)` failed with E0308. The parameter's type is the receiver's type parameter
(`T`), so the literal got no expected type and was lowered as an `Int` or a `String`.

**Decision.** The receiver's type arguments are substituted into the parameter types before the
arguments are lowered, as `ret_of` already does for return types.
- **Method calls:** `receiver_type_args` maps the type's parameters to the arguments of the
  receiver's type (`Box<Double>`: `T` → `Double`). That type comes from `type_of`, so an
  inferred `Box(value: 2.5)` works too.
- **Static calls and constructions:** the arguments are the ones written on the type
  (`Box<Double>(…)`, `Pair<Double, String?>.make(…)`). They are passed as `static_owner_args`
  and taken by `resolve_args`.
- **Memberwise initializers:** a generic field takes the written argument
  (`value: T` → `Double`).
- **Left as before:**
  - the method's own type parameters;
  - receivers whose type arguments are not known (`_`);
  - receivers whose arity does not match.

Generic classes in hierarchies (`class Num: Box<Double>`) are #346 step 7, not yet on main. With
step 7 they go through the same `resolve_args`, and their test belongs with that step.

Test: `tests/run/generic_receiver_literal_args`.

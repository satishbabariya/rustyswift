# Literal arguments through a subclass of a generic class (#391)

#391 made `Box<Double>.put(4)` pass `4.0`: the receiver's type arguments are substituted into
the parameter types before the arguments are lowered. A subclass that binds the type parameter
(`class Num: Holder<Double>`) still failed. `n.put(3)` and `Num(value: 1)` passed an `Int`.

**Decision.**
- **Methods.** `receiver_type_args` finds the class that declares the method (`owner_subst`,
  which return types already use) and takes that class's type arguments as the receiver sees
  them. These are `Num`'s superclass arguments (`T` → `Double`), and for `Pair<Double>` with
  `class Pair<U>: Holder<U>` they are `T` → `U` → `Double`.
- **Initializers.** An inherited initializer is a forwarder whose parameter types already have
  the superclass's arguments substituted (`synthesize_inits`). Overload resolution looked up
  `init` through `methods_on`, which also returns the superclass's `init(value: T)`. That one came
  first and has the same mangled name. A call of a class's initializer now takes the
  candidates from the class's own initializers when it has any.

Test: `tests/run/inherited_generic_literal_args`.

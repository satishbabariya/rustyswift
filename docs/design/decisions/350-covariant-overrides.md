# Covariant overrides (#350)

A method override can narrow its return type, as in Swift. It can return a subclass of the
overridden method's return type (`override func copy() -> Dog` for `-> Animal`, and `IntBox`
for `Box<Int>`), or a value or an optional of a subclass where the overridden method returns an
optional (`Dog` or `Dog?` for `Animal?`). Any other return type is Swift's error, "method does
not override any method from its superclass" (`inherit.rs`, `covariant`).

This follows the design sketch of the issue.

**Slots.** The slot a method's root class declares keeps its signature. A concrete class's impl
of that slot calls the nearest body and converts the result (`covariant_result`). A reference to
a subclass coerces as it is returned. A value where an optional is returned is wrapped in
`Some(…)`. An optional is rebuilt case by case, so that its payload coerces. The `impl P` of a
protocol the root's method meets keeps the root's signature in the same way.

**Typed slots.** A covariant override in a class with subclasses adds a slot with its own
signature to the class's trait: `copy__Dog` in `Dog__Class`. A further override below it
implements that slot as well, converting its result to `Dog`.

**Calls.** The nearest declaration of the method, from the receiver's static class upward,
decides which method a call uses (`covariant_method`, through `receiver_slot`, where #378's
renamed slots are chosen too):
- If it does not narrow, the call uses the root's slot.
- If it narrows, the call uses that class's typed slot. On a leaf class, it calls the leaf's own
  body (`__Puppy__copy`), since no subclass can override it.

Either way, the result has the type the nearest declaration returns. So does the type checker's
view, `methods_on`, which now lists a class's own declarations before its superclasses'.

**Libraries.** `extern_hier_class` declares the same typed slots for a library's classes, so a
client's subclass overrides them as well (`tests/modules/packages/CopiersApp`).

**Not covered:**
- subscripts and read-only computed properties keep the overridden type: an override that
  narrows it is still an error;
- the generic and `async` members of a hierarchy are a separate change
  ([note](346-generic-async-methods.md)).

**Lowering identity.** A program without covariant overrides lowers as before: no typed slot,
no conversion. The order of `methods_on` changes only for a class with a superclass.

**Tests:** `tests/run/inheritance_covariant`, `tests/modules/packages/CopiersApp`, and
`tests/fail/inherit_override_errors`, for a return type that is not covariant.

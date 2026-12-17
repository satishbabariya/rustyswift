# Class `Equatable` and `Hashable` (#346, step 5's `==`/`hash`)

The class-inheritance plan put "`==`/`hash` declared on a base" in step 5. That needs
`Equatable`/`Hashable` on classes at all. Before this change, a class could not declare an
operator ("operator functions on classes are not supported yet"), and a global `func ==` on a
class lowered to `impl PartialEq for Rc<C>`, which Rust's orphan rule rejects. So this PR
changes the lowering of programs that failed before, and the lowering identity check does not
apply. The coordinator approved doing it separately from step 5.

**Decision.** `docs/design/classes.md` section 16 has the shapes. In short:
- `static func ==` (in the class or an extension) and a global `func ==` on two values of a class
  both lower to a body function (`C::ts_op_eq` or a free `ts_op_eq`), recorded in
  `Lcx::class_eqs` by `operator_fn`. They do not get a trait impl there.
- `class_eq_impls` runs after the crate is lowered, when every `==` (including a global one
  declared after the class) is known. For each class it finds the nearest class of its chain
  with a `==` and emits `PartialEq` on the storage, plus on `dyn C__Class` for a class with
  subclasses. The operands are `self.__rustyswift_self.get()` for a class without subclasses, and
  `D__Class::__self_D(self)` (a reference of the declaring class `D`) in a hierarchy.
- `Hashable` adds `Eq`, and `Hash` calling the nearest `hash(into:)` with method syntax, so an
  override dispatches. `Rc<T: Hash + Eq>` makes every class reference a valid `Set` element and
  `Dictionary` key.
- `dog == animal` (different classes of one hierarchy): both operands are lent as
  `x.__self_J()`, references of the nearest common superclass `J`, which is Swift's overload
  choice. Neither operand is consumed.
- Missing members give Swift's "type 'C' does not conform to protocol 'Equatable'" (or
  'Hashable') at the class that declares the conformance, with a note naming what to declare.

**Not supported (errors):**
- other operators on classes;
- a `==` between a class and another type;
- a generic global `==` on a class;
- two `==` for one class.

A hierarchy's `Comparable` conformance stays an error.

**Deviation recorded** in `differences-from-swift.md`: a class's `==` compares two values of
that class.

**Tests:** `tests/run/class_equatable`, `tests/run/inheritance_equatable`,
`tests/fail/class_equatable_errors`, and the book's "Equality and hashing" example.

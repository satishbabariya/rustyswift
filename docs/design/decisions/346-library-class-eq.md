# A library's `==` and `hash(into:)` on a client's subclasses (#346)

After class `Equatable`/`Hashable` (#386), `class_eq_impls` gives each class the `PartialEq`
of the nearest `==` in its chain. It only knew the `==`s of its own crate. So a client's
subclass of a library's `open class Sheep: Hashable` got no `PartialEq` or `Hash`.
`Set<Lamb>` and `lamb == lamb` then failed with rustc errors.

**Decision.** The library's `==` is carried through its interface, the way step 6 carries
slots: the client reads the library's declarations from the interface.
- **In the library**, a public class `==` body is public: `pub fn ts_op_eq` in `impl Sheep`.
  A public global `func ==` on two values of class `C` has the fixed name `ts_op_eq_C`, not the
  numbered `ts_op_eq_N`. A client cannot tell the number, because it depends on the library's
  other global operators and their order. A `==` that is not public keeps today's lowering.
- **In the client**, `extern_class_eqs` reads the interface items (with `extern_crates`) for:
  - a class's `static func ==` → `::Lib::Sheep::ts_op_eq`;
  - a global `func ==` → `::Lib::ts_op_eq_Sheep`;
  - a class's `hash(into:)` (its `Hash` calls the method, which is a slot of the library's
    dispatch trait, so an override in the client dispatches).

  It runs only when a class of the crate has a library superclass.
- The library emits the `PartialEq`/`Hash` impls of its own classes. The client emits them only
  for its own classes, with the operands as references of the library class
  (`Sheep__Class::__self_Sheep(self)`).

**Test:** the `tests/modules` packages `Herd` (library) and `HerdApp`. They cover:
- a library `static func ==` and `hash(into:)`;
- a library global `==`;
- client subclasses two levels deep, with an overriding `hash(into:)`;
- mixed operands;
- `Set` and `Dictionary` keys.

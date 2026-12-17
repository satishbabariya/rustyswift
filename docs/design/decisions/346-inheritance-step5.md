# Class inheritance, step 5: casts and protocols (#346)

This is step 5 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
section 10, and section 5). It covers casts to classes with subclasses, `AnyObject`, inherited
conformances, `T: Base` constraints, `deinit` chains and printing. `==` and `hash` declared on a
base are left to a separate PR on class `Equatable`/`Hashable`, which changes lowering for plain
classes too.

Plain classes are not touched: `tests/lowering/same_as_base.sh` reports 0 differ. That check now
also counts a program as using inheritance when its lowered Rust has a dispatch trait
(`__Class`). The inheritance tests that declare no `override` (such as `inheritance_upcasts`)
were not detected before; they differ from the base only by the new `ts_cast` methods.

**Downcasts** (`hier.rs`, `dispatch_cast`; runtime `class.rs`). As in the proposal (5.2):
- `Class::ts_cast(self: Rc<Self>, TypeId) -> Option<Box<dyn Any>>` defaults to `None`.
  `ClassObject::ts_cast` forwards to it, so it is also reachable from `AnyObject` and `any P`.
- Each concrete class of a hierarchy implements it with one `if` per dispatch class among
  itself and its ancestors, boxing `self as Rc<dyn D__Class>`.
- `ts_downcast_dyn::<dyn D__Class, _>(&x)` calls it and unboxes. `is` adds `.is_some()`;
  `as!` adds `.expect("Could not cast value to 'module.D'")`.
- The proposal put `ts_cast` on `ClassObject`. It is on `Class` too, because `impl Class for X`
  is what the lowering emits per class; the `ClassObject` blanket forwards.
- The cast's source is borrowed: for a dispatch-class source, `&x.__self_S()` (method syntax, so
  `&dyn S__Class`, `Rc` and `&Rc` all work, including `borrowing` parameters).
- A cast to a superclass of the static type is Swift's upcast with Swift's warning ("conditional
  cast from 'Dog' to 'Animal' always succeeds", "'is' test is always true", "forced cast ...
  always succeeds; did you mean to use 'as'?"). `as?` and `is` clone the reference, since a cast
  reads its operand. `as` to a subclass is Swift's error ("... did you mean to use 'as!' to force
  downcast?").
- A cast to a leaf class keeps `ts_downcast` (exact `Any` downcast).

**Conformances** (`hier.rs`, `hier_protocol_impls`). Section 5.4, with these differences:
- A protocol adopted by a class is a supertrait of its dispatch trait. Each concrete class `X`
  gets `impl P for X`, whose methods call the nearest body (`__Y__m`) of the requirement in `X`'s
  chain, so a requirement met by an overridable method dispatches.
- **A witness gets no slot.** If a requirement `m` were both a slot of `A__Class` and a method of
  `P` (a supertrait of `A__Class`), `x.m()` would be ambiguous in Rust (E0034). So a member that
  witnesses a protocol requirement of the hierarchy is not a dispatch slot: the protocol's method
  is the slot. Its body `__A__m` exists as for any overridable member, and overrides replace it
  in `impl P for X`.
- That rule needs the protocol to be known where the member is declared. A subclass adopting a
  protocol whose requirement is a method a superclass declared before is therefore an error that
  says to declare the conformance on the superclass. It is reported once, at the adopting class.
  (#378 lifts this within a crate: [378-adopt-inherited-member.md](378-adopt-inherited-member.md).)
- A stored property that meets a property requirement gets a getter body, as a computed one.
- A non-class protocol also gets `impl P for Rc<dyn A__Class>` (deref forwarders), because the
  generic `Rc<__T: P + Class>` forwarder does not cover a trait object.
- `CustomStringConvertible` (also through a refining protocol) and `CustomDebugStringConvertible`
  are accepted. Other standard library protocols, protocols with associated types and static
  requirements are errors for now. `Equatable`/`Hashable` come in the next PR.

**`T: Base`** (`ty.rs`, `bound_into`; `hier.rs`, `hier_rc_blanket`). A constraint to a dispatch
class is the bound `Base__Class`, with the blanket
`impl<X: ?Sized + Base__Class> Base__Class for Rc<X> where Rc<X>: P` (one `where` per non-class
protocol in the chain, which `Base__Class` has as supertraits). Members of `x: T` resolve through
the trait, and stored properties through `class_prop_of`, which now looks through a generic
parameter. A constraint to a class without subclasses is an error that says to use the class
itself (the proposal allowed either).

**`deinit` chains.** Already emitted by step 2 (`Drop` on the concrete storage, running each
level's body from the subclass up); step 5 adds the run test with an `Optional` set to `nil`,
which drops at the same point as Swift's ARC.

**Printing.** `impl Class for X` sets `ts_description` to `description` when any class of the
chain conforms to `CustomStringConvertible`, so `print`, interpolation and `AnyObject` show the
dynamic class's `description`, or `module.X` otherwise. In the first case `Display` is also
emitted for the class and for `dyn X__Class`.

**Tests.** `tests/run/inheritance_casts`, `tests/run/inheritance_protocols`,
`tests/fail/inherit_protocol_errors`, and the book's inheritance section.

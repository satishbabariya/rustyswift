# A subclass adopting a protocol through an inherited member (#378)

`class Dog: Animal, Speaker` where `Animal` declares `speak()` was an error after inheritance
step 5. `Animal__Class` has a slot `speak`, and `Speaker` (a supertrait of `Dog__Class`) has a
method `speak`, so Rust calls `dog.speak()` ambiguous (E0034).

**Decision: rename the slot, not the protocol's method.**
- `slot_alias` (`hier.rs`) names the slot `ts_Animal_speak` when:
  - the class `D` that first declares the member is a dispatch class;
  - `D`'s own chain does not adopt a protocol requiring it (if it did, the member would be a
    witness, with no slot);
  - and a class below `D` adopts such a protocol.

  It is computed from the index, so call sites lowered before the class agree with it.
- The slot's default still calls `__Animal__speak`. Overrides fill the renamed slot in each
  concrete class's `impl Animal__Class` (`HierClass::slot_members` maps the slot back to the
  member's Rust name).
- `impl Speaker for X` gets `fn speak(&self) { self.ts_Animal_speak() }`, which dispatches. So
  does `impl Speaker for Rc<dyn X__Class>`.
- **Calls:** a method call, or a computed-property read, on a value of a class of the hierarchy
  or of a generic `T: Base` uses the slot's name (`receiver_slot`, at the method-name choke
  point of `expr.rs` and in `member`).
  - Rust's method syntax still autoderefs, so `Rc`, `&dyn`, `&Rc` and `self` receivers need no
    special form.
  - `super.speak()` keeps the member's name, which `SuperRename` turns into the superclass's
    body.
  - Calls through the protocol (`any Speaker`, `T: Speaker`) use `speak`.

The coordinator's sketch called the dispatch trait with a fully qualified path at the call sites.
That path needs a receiver expression of the exact type. The rename avoids this, and the calls
keep method syntax.

Only the property getter is renamed; a setter requirement did not collide in the tests.

**Still an error:** a client's subclass of a library class adopting a protocol through the
library class's member. The library's slot names are fixed when the library is compiled.
`slot_alias` looks only at the classes of `D`'s own crate, so a library and its clients agree
on every name.

Tests: `tests/run/inheritance_adopt_inherited`. The Speaker case of
`tests/fail/inherit_protocol_errors` is now a `not-error`.

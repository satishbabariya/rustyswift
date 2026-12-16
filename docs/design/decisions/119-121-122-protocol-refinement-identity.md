# #119, #121, #122 — `=== nil`, refined-protocol extension members, `some P: Clone`

## #119 — `x === nil`

**Lowering.** `x === nil` → `ObjectRef::ts_object_id(&x).is_none()` (`!==` → `is_some()`); works
for `C?`, weak and unowned references. Two `nil`s still go through `ts_identical`.

## #121 — a refined protocol's extension member shadows the parent's

**Decision.** A member declared in an (unconditional) extension of `Pet: Animal`, not a
requirement of `Pet`, that `Animal` (requirement or extension) also has, is not emitted in
`trait Pet` (Rust would report both as applicable). Instead it is emitted in `impl Animal for T`
for every type `T` conforming to `Pet`, overriding `Animal`'s default. With several refining
protocols, the most refined one wins; a member the type declares itself wins over all.
`Rc<C>` forwarders forward such members too, so classes work.

**Deviation.** Swift dispatches non-requirement extension members statically, so a `Dog` used as
`T: Animal` or `any Animal` would get `Animal`'s version; tswift gives `Pet`'s.

Classes conforming to a refined protocol now also get the parent protocol's impl (as structs
already did).

## #122 — `some P` is `Clone`

**Decision.** `some P` lowers to `impl P + Clone` in parameters and results, matching generic
parameters (implicitly `Copyable`). A `~Copyable` in the bounds suppresses it.

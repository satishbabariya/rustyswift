# #198 — static dispatch of shadowing protocol-extension members

**Problem.** With `protocol Pet: Animal`, both `extension Animal` and `extension Pet` may
declare `func intro()`. #121 avoided Rust's ambiguity by putting `Pet`'s `intro` into
`impl Animal for T` for every `T: Pet`: dynamic dispatch. Swift dispatches non-requirement
extension members statically, by the receiver's static type, so a `Dog` used as `T: Animal`
or `any Animal` must get `Animal`'s `intro`.

**Decision.** There are two cases, decided per member key:

- **The parent member is a requirement** (declared in `protocol Animal { … }`): the refined
  extension's member is a more specific *default*, and Swift uses it as the conforming type's
  witness. Kept from #121: it goes into `impl Animal for T` for each `T: Pet` (most refined
  wins; the type's own member wins over all).
- **Both are extension-only members:** dispatch is static.
  - Declaration: `Animal`'s `intro` stays a default method of `trait Animal`. `Pet`'s is
    declared in `trait Pet` as `ts_ext__Pet__intro` (`item::ext_member_name`). It is never
    injected into impls, so nothing overrides `Animal`'s.
  - Call (`lower/dispatch.rs`): for `recv.intro(…)` (also implicit `self`), take the receiver's
    static type and collect the protocols it is known to conform to, transitively. That means
    a concrete type's conformances, a generic parameter's bounds (tracked by
    `Lcx::push_generics`), `any P` / `some P`, or `Self`/`self` inside a type or protocol
    extension. Among the protocols that declare a shadowing member, pick the most refined one
    the receiver conforms to and call its renamed member. If none applies, the call is the
    ordinary one (the root's). A type that declares `intro` itself keeps its own.
  - Unknown receiver type: if some protocol declares a shadowing member and the receiver's
    type cannot be told, the call is an error, `ambiguous use of 'intro'`, with a note to
    add a type annotation. tswift never guesses. (If a non-protocol type also has a method of
    that name, the call is left to rustc.) Two applicable protocols where neither refines the
    other give the same error.
- Diagnostics show `ts_ext__P__name` as `name` (`diagnostics::text::demangle`).
- Closures over an Array of existentials (`animals.map { $0.intro() }`) now know their
  parameter's type.

**Deviations.** Receivers that tswift's type environment does not type (destructured `zip`
elements, `Optional.map` closures) get the ambiguity error where Swift would compile.

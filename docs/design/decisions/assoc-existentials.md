# Existentials of protocols with associated types

`any Container`, `any Container<Int>` (Swift 5.7, SE-0309, SE-0346, SE-0353) and opening an
existential for a generic parameter (SE-0352). Lowered in `lower/assoc_exist.rs`.

## Decision

Rust's `dyn Container` must fix every associated type, so `any P` cannot be `Box<dyn P>`. The
`any Collection<T>` of #605 picks one concrete type (an Array, an `AnySequence`), which works
for standard protocols whose members are all derivable from iteration, but not for a user
protocol, whose members are arbitrary. So `any P` is a box of a *companion trait* the compiler
writes from `P`'s lowered trait, the way `any P` of a plain protocol is `Box<dyn P>` with its
clone glue (`__TsClone_P`):

- `any P` is `Box<dyn __TsDyn_P>`. Each instance requirement is `__ts_dyn_m`, with each
  associated type erased as Swift erases it, to its upper bound: `Any` (`Box<dyn SwiftAny>`),
  or `any Q` for `associatedtype Item: Q`; `Self` in a result is `Box<dyn __TsDyn_P>`, in a
  parameter `&dyn Any`. A blanket `impl<__T: P + Clone + 'static> __TsDyn_P for __T` converts
  results through `P::__ts_erase_A` (a hidden member that each conformance overrides to box a
  printable value so that it prints, `rustyswift_rt::AnyBoxer`) and downcasts `Self` arguments.
- `any P<Int>` is `Box<dyn __TsDynC_P<i64>>`: the same trait with the primary associated types
  as type parameters, implemented by `impl<__T: P> __TsDynC_P<<__T as P>::Item> for __T`.
  `__ts_dyn_erase` converts it to `any P`.
- `impl P for Box<dyn __TsDyn_P>` (associated types = their erasure) and
  `impl<A> P for Box<dyn __TsDynC_P<A>>` forward each requirement to the object. This is what
  makes calls on `any P` type-check against `P` itself, and what opens an existential: a
  generic `T: P` simply takes the box (`T = Box<dyn __TsDyn_P>`).
- Casts reuse the conformance tables of #608/#610: a conforming value boxes itself as
  `Box<dyn __TsDyn_P>`. For `as? any P<Int>`, the erased value hands out a copy boxed with its
  own associated types (`__ts_dyn_typed`, a `Box<dyn Any>` holding
  `Box<dyn __TsDynC_P<<T as P>::Item>>`), which is downcast to the requested
  `Box<dyn __TsDynC_P<i64>>`; a box that was boxed again answers for the value inside
  (`__ts_typed_value`).
- A protocol without associated types whose `any P` is passed for a generic parameter gets
  `impl P for Box<dyn P>` (as `open` generic methods already did, #423).

The companion items are written only for protocols whose `any P` the program names (or that a
library exports), so programs without them generate nothing new; no runtime code beyond the
generic `AnyBoxer` helpers.

## Deviations (errors, Swift-style)

- No `any P` when an associated type has a bound other than one protocol whose `any` exists
  (`Hashable`, `Equatable`, compositions), or when `P` refines another protocol, has a `where`
  clause, generic, `async` or subscript requirements, or is class-constrained.
- On `any P`, a member taking an associated type or `Self`: Swift's own error. A member whose
  result mentions an associated type other than as itself, an Optional or an Array of it
  (`[(Item, Int)]`): an error, where Swift erases it.
- Opening an `any P` of a protocol without associated types but with `Self`, static or
  initializer requirements: an error.
- A value of a generic type erased to `Any` prints as `<value>` (as any generic value boxed as
  `Any`).

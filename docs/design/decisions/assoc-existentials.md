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

## Round 2

- Structural results: an associated type inside a tuple, an Array, an Optional or a Dictionary
  value (`[(Item, Int)]`, `[Key: Item]`) is erased piece by piece by the blanket impl, and an
  argument of such a type is converted back (each erased associated value downcast).
- `associatedtype Key: Hashable` (or `Equatable`, `Comparable`) erases to `any Hashable`, which
  is `rustyswift_rt::SwiftAnyEq`: a `Box<dyn SwiftAny>` with `eq`/`hash`/`cmp` function pointers
  captured from the concrete type when it is erased, so it is `Eq + Hash + Ord` itself.
- Refinement: a protocol that inherits a protocol with associated types has one too (a fixpoint).
  Its companion trait has the members of the whole chain (each called through the protocol that
  declares it), `Box<dyn __TsDyn_Q>` implements every protocol of the chain, and an `any Q`
  converts to `any P` of a parent by boxing a copy. Parents from the standard library
  (`Hashable`, `Equatable`, `Comparable`, `CustomStringConvertible`) become companion members
  `__ts_dyn_eq`/`hash`/`cmp`/`describe` and impls of the std traits on `dyn __TsDyn_Q` (not on
  the `Box`, which std already covers).
- `where Key: Hashable` on its own associated types merges into their bounds (and into the
  blanket impl's where clause); `where Item == Int` on an inherited one fixes it: no erasure.
- `async` requirements become companion methods returning `Pin<Box<dyn Future>>`; subscript
  requirements (the lowered trait's `SubscriptGet`/`SubscriptSet` supertraits) get companion
  getters and setters and `SubscriptGet`/`SubscriptSet` impls on the box.
- Opening an `any P` of a protocol without associated types but with `Self` requirements: a
  `Self` result goes through the clone glue's `__ts_any_P`, a `Self` parameter through a new glue
  member `__ts_open_P(&self, &dyn Any)` that downcasts.
- A generic value in an `Any` prints as itself: `any_value` picks its describer with a
  specialization trait (`TsDescriber`) of the runtime, which already uses `specialization`.

## Round 3

- An associated type whose name a Rust supertrait's associated type also has (`Iterator::Item`,
  `Add::Output`, the runtime's `SubscriptGet::Value`) is projected as `<T as P>::Item`
  (`Index::assoc_qualifier`): `T::Item` would be ambiguous (E0221) or, in a supertrait bound,
  cyclic (E0391). Only protocols that refine a trait outside the program, or have a subscript
  requirement, are qualified.
- A class-constrained protocol's `any P` is `Rc<dyn __TsDyn_P>`, like `Rc<dyn P>` without
  associated types: the companion refines `ClassObject`, its blanket impl is for the object
  (`Leaf`, not `Rc<Leaf>`), and `impl P for dyn __TsDyn_P` lets the class protocol's own
  `impl P for Rc<T>` cover the existential. Identity, casts and printing are the class
  existential's. `any P<Int>` is `Rc<dyn __TsDynC_P<i64>>`, which converts to `any P` through
  `__ts_dyn_erase(self: Rc<Self>)`, the same object.
- `Identifiable`'s companion is written in the core, with the conformance glue whatever the core
  uses. `any Sequence`, `any Collection` and `any IteratorProtocol` without an element are those
  of `Any` (`AnySequence<Any>`, `[Any]`, `AnyIterator<Any>`), and a sequence passed for one has its
  elements boxed (lazily for `any Sequence`).
- A protocol with a generic requirement has a companion too. The box's own member is generic and
  boxes the arguments of a type parameter as `Any`; the companion calls the value's member with
  `Any` for the type parameter, so its constraints must be ones `Any` meets.
- Static requirements and initializers of an opened `any P`: the call that opens it remembers
  what to call them on in a thread-local stack (`ts_open_arg`, guarded by a temporary of the
  call's statement): a copy of the box (whose companion has a member per static requirement), or
  for a protocol without associated types the value's metatype (`__TsMeta_P`). The box's static
  member calls the latest one (`ts_opened`). The stack is a field of the runtime's one
  thread-local (`errors::TsLocals`): a second thread-local would add code of its own to the
  runtime and move the code of every program.
- A type parameter that another parameter mentions is not opened (Swift's error).

## Deviations (errors, Swift-style)

- No `any P` when `P` has a `where` clause other than bounds on its own associated types or
  `==` on an inherited one, or is class-constrained and refines `Sendable`.
- A class-constrained protocol's instance requirement that takes or returns `Self` goes through
  a hidden member in which `Self` is an `Rc<dyn ClassObject>` (`class-protocol-self.md`); `any P`
  forwards that member, and calls one returning `Self` on the reference.
- On `any P`, a member taking an associated type or `Self`: Swift's own error.
- A generic requirement whose type parameter has a constraint `Any` does not meet: an error on
  `any P`, and opening such an `any P` is one too.
- `any Hashable` compares with `==` (Swift requires `AnyHashable`).

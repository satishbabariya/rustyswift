# `any P` is copyable for every conformer (#201)

**Decision.** `Box<dyn P>` is `Clone` for every protocol `P` that `any P` can be formed from,
whatever its conformers are. Swift requires every conforming type to be `Copyable` (unless the
protocol suppresses it, which tswift does not support), so tswift requires every conformer to be
`Clone`, which every struct, enum and class reference is. This replaces #123's whole-module
condition (all conformers known, non-generic structs or enums).

**Which protocols** (`Lcx::compute_clone_protocols`, a fixed point over the module and the
interfaces it imports): not class-constrained (that existential is an `Rc`, already `Clone`); no
`Self`, static, generic or associated-type requirements, in the protocol or its unconditional
extensions; no primary associated types or `where` clause; it refines only such protocols, or
`Error`, `CustomStringConvertible`, `CustomDebugStringConvertible`, `Sendable`. The answer depends
only on declarations, so a library and its clients compute the same set.

**Lowering.**
- The protocol: hidden supertrait `__TsClone_P` with
  `fn __ts_clone_P(&self) -> Box<dyn P> where Self: 'static`, a blanket impl for every
  `P + Clone` type, and `impl Clone for Box<dyn P>`. The `where Self: 'static` on the method (not
  a `'static` bound on the blanket impl) lets generic conformers (`struct W<T>: P`, whose impl has
  no `'static` bounds) implement it.
- A class: its object type implements `P` (`impl P for C`) and is not `Clone`, so the class
  lowering adds `impl __TsClone_P for C` (with the class's generics) whose method is
  `unreachable!()`. An `any P` holds the reference `Rc<C>`, which the forwarder
  `impl<T: P + Class> P for Rc<T>` makes a `P`, and which the blanket impl covers.
- A public protocol now always gets that `Rc` forwarder, so a client module's classes can
  conform to it and be used as `any P`.
- Derives: a struct or enum holding an `any P` of such a protocol (or of a class protocol)
  derives `Clone`. It still derives no `Debug`.
- The hidden trait is a Rust item like the others, so the module splitter imports it into the
  other files of a module, and a library's glob import gives it to clients.

**Deviations.** None for protocols that `any P` can be formed from. A conformer that is not
`Clone` (a struct holding `any Error` or a composition `any P & Q`) is reported as not
conforming. Swift would accept it, because those existentials are copyable there.

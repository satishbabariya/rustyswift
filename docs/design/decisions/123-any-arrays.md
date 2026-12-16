# `[any P]` supports the copying collection operations (#123)

**Decision.** `any P` (`Box<dyn P>`) is `Clone` when the compiler can see that every value it may
hold is copyable. The runtime's Array methods (`map`, `forEach`, `filter`, `reduce`, `removeAll`,
a subscript read, a dictionary lookup) are generic over `Element: Clone`, the same rule as
Swift's implicit `Copyable`, so with `Box<dyn P>: Clone` all of them work on `[any P]` and
`[K: any P]` unchanged.

**Lowering.** For a protocol `P` that qualifies, `protocol()` emits:

```rust
#[doc(hidden)] trait __TsClone_P { fn __ts_clone_P(&self) -> Box<dyn P>; }
impl<__T: P + Clone + 'static> __TsClone_P for __T { fn __ts_clone_P(&self) -> Box<dyn P> { Box::new(Clone::clone(self)) } }
impl Clone for Box<dyn P> { fn clone(&self) -> Self { (**self).__ts_clone_P() } }
```

and adds `__TsClone_P` as a supertrait of `trait P`, so the clone goes through the vtable. These
items are built from source text (`tokens::parse_items`) because they hold nothing from the
user's program but the protocol's name.

**When a protocol qualifies** (`existential_clone_ok`): `P` is not class-constrained (a class
existential is an `Rc` and already `Clone`), inherits no protocol, its requirements are
methods and properties that do not mention `Self` (a `Self` requirement makes the trait not
dyn-compatible, so there is no `any P` to clone), and it has at least one conformer in the crate.
Every conformer must be a non-generic struct whose fields can derive `Clone`, or a non-generic
enum whose payloads can. A generic or class conformer, or one from another module, keeps the
old behaviour: no `Clone` for `any P`.

**Deviations.** Swift copies any existential. tswift does it only when every conforming type is
known and copyable. Otherwise the copying operations on `[any P]` still fail to compile, and
`for x in borrow xs` remains the way to read them. Conformances added in another module
cannot widen the set, because the supertrait is part of `P`: a type there that is not `Clone`
cannot conform to a qualifying protocol.

**Also.** `xs.reduce(0) { … }` over `[any P]` no longer types the initial value as the element
type: an existential is never the accumulator's type by default.

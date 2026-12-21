# `Self` in the requirements of class-constrained protocols

```swift
protocol Linked: AnyObject {
    var next: Self? { get }
    func joined(_ other: Self) -> Self
}
```

A class-constrained protocol `P` lowers to `trait P: ClassObject`, implemented by each
conforming class's object struct (`impl P for L`, or `impl P for Sub` in a hierarchy, where `P` is
a supertrait of the dispatch trait `Base__Class`). References are covered by one blanket impl,
`impl<__T: ?Sized + P> P for Rc<__T>` (an `Arc` for `Sendable` classes), which serves `Rc<L>`,
`Rc<dyn Base__Class>` and `any P` (`Rc<dyn P>`) alike. In Swift, `Self` is the reference. The
trait's `Self` is the reference only in the blanket impl. In the object's impl it is the object
struct, which no Swift value has. Before this change such a requirement leaked raw rustc errors
on `main` (#616 turned them into one rustyswift error).

## Options considered

1. **Make the handle the trait's `Self`**: implement `P` for `Rc<L>` instead of `L`. The impl for
   references, `any P` (`Rc<dyn P>`, which then needs `dyn P: P` for a different `Self`) and the
   dispatch traits (`Base__Class: P`, whose objects are `dyn Base__Class`) all depend on the
   object implementing `P`. Moving the impl would rewrite every class protocol's lowering. Every
   other requirement already works through the object.
2. **An adapter trait for `Rc<L>`**: a second trait `P__Ref` with the `Self` requirements,
   implemented for the references, which generic code would be bounded by. Every `T: P` bound
   and every `any P` would then need both traits. A hierarchy's override still has to dispatch
   through the object, which knows its dynamic class.
3. **A hidden dyn-compatible member per requirement (chosen)**: keep `impl P for L`. The
   requirement `m` becomes `where Self: Sized`, which keeps `dyn P` and the dispatch traits. It gets
   a hidden `__ts_self_m` in which each `Self` is `Rc<dyn ClassObject>`, the *carrier*. This is
   the approach of #576 (`self-results.md`), extended from results to parameters.

## Lowering (`lower/class_self.rs`)

For each instance requirement whose parameters or result have `Self`, `Self?` or `[Self]`:

- **Trait**: `fn m(&self, other: Self) -> Self where Self: Sized;`, and
  `fn __ts_self_m(&self, other: Rc<dyn ClassObject>) -> Rc<dyn ClassObject>`, whose default
  never runs.
- **References** (`impl<__T: ?Sized + P> P for Rc<__T>`): `m` converts each `Self` argument with
  `ts_self_object` (an `Rc::new` of the reference, as `Rc<dyn ClassObject>`). It calls
  `P::__ts_self_m(&**self, …)` and converts the result back with `TsSelfHandle::ts_like(self, &r)`.
  The forwarder also passes `__ts_self_m` itself through.
- **Objects** (`impl P for C`, a post-pass over the crate's impls): the class's witness moves to
  an inherent `impl C`, where calls on the class still find it. `__ts_self_m` calls the witness
  and converts its carriers to the witness's own parameter types with
  `TsSelfHandle::ts_from_object`. A non-final class's witness takes the base class
  (`same(_ other: Base)`), so a subclass's object accepts any `Base`, as in Swift. `m` gets a
  body that never runs, because nothing holds a value of the object's type.

The runtime part (`rustyswift-rt/src/class.rs`) is `TsSelfHandle`, implemented for `Rc<T>` and
`Arc<T>`, and `ts_self_object`. They add no statics and are `#[inline]`:

- `ts_from_object` downcasts the carrier with the class's own `ts_cast` (a class without
  subclasses checks the type id).
- `ts_like` gives back a reference of the receiver's own type. When the object has the
  receiver's dynamic class (the usual case: `me()`, `copy()`), it rebuilds the reference from the
  object's address and the receiver's pointer metadata (the `dyn` vtable), so `Rc<dyn P>`,
  `Rc<dyn Base__Class>` and `Rc<Sub>` all come back as themselves without knowing their trait.
  Otherwise it downcasts.

### Calls

- **Generic code** (`T: P`, `T` = `Rc<L>`): the reference's impl. `Self` is `T`, as in Swift.
- **`any P`**: `x.me()` resolves to the same impl with `Self = Rc<dyn P>`. The type environment
  gives a requirement returning `Self`, `Self?` or `[Self]` on a class existential (and a property
  of such a type) the type `any P`. A requirement taking `Self` stays Swift's error on `any P`.
- **A class receiver** whose requirement takes `Self` (`sub.same(base)`), or any such
  requirement called on `self` in the class's own methods: the reference's impl would take a
  `Sub`, and in a hierarchy's dispatch-trait body `self` is unsized. So the call lowers to
  `P::__ts_self_m(&**r, carriers…)` directly (`class_self_direct_call`), with the arguments
  lowered as the class's own method types them (`Base?`, `[Base]`).
- **Protocol extension methods** whose bodies use such a requirement are `where Self: Sized +
  Clone`, like the extension methods returning `Self` of #576. On a class, they run on the
  reference.
- **Covariant results**: an override returning `Self` in a subclass is reached through the
  object's `__ts_self_m` (dynamic dispatch, as with every protocol witness of a hierarchy). The
  caller's static type comes from `ts_like` or the existing covariant-result cast
  (`self-results.md`).

### Existentials of protocols with associated types (`assoc_exist.rs`)

`any P<Int>` of a class protocol is `Rc<dyn __TsDynC_P<i64>>`. The erased traits forward the
hidden `__ts_self_m` like any other member. The `where Self: Sized` requirement itself is left
out of `impl P for dyn __TsDynC_P<…>`, which Rust allows for an unsized type. The reference's
impl then serves `m` on the existential.

### Libraries

A client's class may adopt a library's public class protocol. Before any body is lowered, the
client reads the protocol's requirements with `Self` from the library's interface
(`extern_class_self_reqs`), so its classes' impls and direct calls get the same treatment. The
library's trait and its reference impl already carry the hidden members.

## Relation to #576

#576 (`self-results.md`) handles requirements *returning* `Self` of protocols that are not
class-constrained when a class meets them. It uses hidden members on the object
(`__ts_rc_m(&self) -> Rc<Self> where Self: Sized`, plus `__ts_obj_m -> Option<Rc<dyn
ClassObject>>` for hierarchies). The two share the idea of moving the witness to an inherent
impl and reaching it through a hidden, `Self`-free member. They were not merged into one
mechanism, because for a non-class protocol the trait is also implemented by structs and enums,
and its `Self` must stay the value type there. A class protocol has only objects, so one carrier
type covers parameters and results, and the reference impl does all the conversions.

## Deviations and errors

- `Self` may be nested in optionals, arrays, tuples and dictionary values, at any depth
  (`[String: Self]`, `(Self, Int)`, `[[Self]]`), and a requirement may `throw`. The carrier
  type replaces each `Self` (`Result<OBJ, _>` for `throws`), and `map_shape` in
  `lower/class_self.rs` converts each level.
- A generic requirement gets a generic hidden member (its `where Self: Sized` dropped), an
  `async` one an `async` hidden member, which the closure-member pass erases like any `async`
  requirement (`dyncompat.rs`), and the calls await it. A settable `Self` property's
  `__ts_set_ref_x` is a requirement with `Self` too (`__ts_self___ts_set_ref_x`); its `&mut self`
  `ts_set_x` is `where Self: Sized`, and the reference's calls the reference's `__ts_set_ref_x`.
  Swift lets only a final class meet a settable `Self` property.
- A protocol with a generic or `async` requirement is no supertrait of a dispatch trait
  (`static_protocol`), so `impl P for dyn X__Class` has its own hidden members: each calls the
  slot that the requirement's witness calls, or the protocol extension's implementation on the
  root's reference (`class_self_impls`). See `class-protocol-generics.md`.
- `Self` in a function type or a dictionary's key: an error naming the protocol. A function
  type would need a carrier in each direction (a closure that converts its arguments back), and
  a key needs `Hashable` objects; Swift lets only final classes meet the first. A static
  requirement with `Self` keeps the existing error for static requirements of class protocols.
- A protocol extension's implementation of such a requirement is moved to a hidden trait member
  `__ts_default_m` (`where Self: Sized + Clone + ObjectRef`). The requirement keeps no body, and
  the object of a class without its own witness implements `__ts_self_m` by calling the default
  on its own reference (`self.__self_Root()` in a hierarchy, the stored self reference
  otherwise). This works for another module's protocol too.
- Swift's rule for non-final classes is now checked (`inherit::self_conformances`): a requirement
  with `Self` in a result or property type other than `Self` or `Self?` (`-> [Self]`) cannot be
  met by a non-final class, nor by a protocol extension's implementation in one, and a property
  requirement of type `Self` or `Self?` needs a property of that type.
- A `Self` argument whose object is not of the witness's class cannot occur in Swift. Here it
  would trap ("a 'Self' of another class").

The cost is one small `Rc` allocation for each `Self` value that crosses the trait as a
carrier. Requirements without `Self` are unchanged.

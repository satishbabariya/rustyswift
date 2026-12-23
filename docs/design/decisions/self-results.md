# Covariant `Self` results of class methods

Swift gives a method returning `Self` (or `Self?`) the type of the class it is called on:
`Tri.make()` is a `Tri` when `make` is declared in `Shape`, and `sub.copy().subOnly()` type
checks. rustyswift lowered such a method once, in the class that introduces it, so its Rust
result was that class's reference (`Rc<dyn Shape__Class>`) wherever it was called, and
`let t: Tri = Tri.make()` was a Rust type error.

## The call

The type environment already gave the call the receiver's class (`Self` is substituted with
the owner in `ret_of`). The lowering now matches it: after lowering a call
(`Lcx::covariant_self_result`, from `expr_with`), when

- the callee is a method or type member (`x.m(…)`, `X.m(…)`, or `m(…)` on `self`),
- its declared result is `Self` or `Self?`,
- the call's type is a class `X` with a superclass, and
- the topmost class of `X`'s chain that declares the method is not `X` (a class's own method
  already returns its own object),

the result is downcast to `X`: `ts_downcast::<X, _>(&v).unwrap()` for a class without
subclasses, `ts_downcast_dyn::<dyn X__Class, _>(&v).unwrap()` for one with them. The downcast
cannot fail: a `Self` result is an object of the receiver's class or a subclass. A `Self?`
result maps the optional. A throwing method's call is still a `Result` outside a `try` that
unwraps each call (`in_known_try`), so the result is mapped there. An expression lowered again
around its own lowering (an optional promotion) is not cast twice (`Lcx::self_cast`).

`Sendable` classes (an `Arc`, which cannot have subclasses) and `rethrows` methods are left as
they were.

## Protocol extension methods

`extension P { func me() -> Self { self } }` failed for every conformer: the trait's default
method copied `self` without a `Clone` bound, and the method made `dyn P` (and so a class's
dispatch trait, which `P` is a supertrait of) not dyn-compatible. A protocol extension's method
whose result mentions `Self` is now `where Self: Sized + Clone`. A class conforms through its
reference (`impl P for Rc<__T>`), so on a class `Self` is `Rc<C>`, the receiver's class, and on
a struct it is the struct. `-> Self?` and `-> [Self]` work the same way.

## Errors

- `-> [Self]` (or any result with `Self` inside another type) in a class: Swift's
  `covariant 'Self' or 'Self?' can only appear at the top level of method result type`
  (`inherit::check`).
- A class relying on a protocol extension's implementation of a requirement returning `Self`,
  a static requirement whose type mentions `Self` of a class in a hierarchy, and, in a
  hierarchy, an `async` method requirement or one with `Self` inside another type: errors naming
  the class (`lower/self_reqs.rs`, `lower/class.rs`, `lower/hier.rs` `hier_static_reqs`).
- Swift's rules for non-final classes (`inherit::self_conformances`): a witness of a
  requirement returning `Self` must itself return `Self` (`method 'copy()' in non-final class
  'C' must return 'Self' to conform to protocol 'P'`), a witness of an initializer requirement
  must be `required` (`initializer requirement 'init(x:)' can only be satisfied by a 'required'
  initializer in non-final class 'C'`, `... in the definition of non-final class 'C'` from an
  extension), and `Self(…)` needs a `required` initializer (`constructing an object of class
  type 'Self' with a metatype value must use a 'required' initializer`).

## Protocol requirements returning `Self` met by a class

A class conforms with `impl P for C` (its object struct) and its reference forwards through
`impl<__T: P + Class> P for Rc<__T>`. In `P`, `Self` is the conformer: the object's struct for
the first impl, the reference for the second. A requirement returning `Self` (`func copy() ->
Self`, `static func make() -> Self`, `init(seed:)`, also `Self?` and throwing methods, and `async` ones outside a hierarchy) is met
through hidden trait items (`lower/self_reqs.rs`):

- `__ts_rc_copy(&self) -> Rc<Self> where Self: Sized` (`__ts_arc_` for `Sendable` classes,
  which are an `Arc`). The object's impl implements it with the class's witness, which stays an
  inherent method returning the reference; the requirement itself is `unreachable!()` there.
  The reference's forwarder implements `copy` as `<__T as P>::__ts_rc_copy(..)`, so through
  `T: P` and `any P` the class's witness runs. Static and init requirements forward the same
  way (`T.make()`, `T(seed:)`, `T.init(seed:)`).
- In a hierarchy, the reference is `Rc<dyn C__Class>`, so `Self` there cannot be recovered
  statically: `__ts_obj_copy(&self) -> Option<Rc<dyn ClassObject>>` is dispatchable (and
  `where Self: Sized` for initializers). Each class's object impl returns its own object (a
  subclass's impl is generated from the inherited witness, so `Self(…)` in it builds the
  subclass), `__ts_rc_` downcasts it to the object's class, and `impl P for Rc<dyn C__Class>`
  downcasts it to the dispatch trait. The downcast cannot fail. A hierarchy's init requirement
  is `where Self: Sized`, so `dyn C__Class` stays dyn-compatible.
- `any P` (a copyable existential, `compute_clone_protocols`): a call `x.copy()` on an `any P`
  has type `any P` (`tyenv::method_ret`) and lowers to a hidden `__ts_any_copy` of the
  existential's glue trait `__TsClone_P`, whose blanket impl boxes `P::copy(self)`.
- `C.self` passed where a generic `T.Type` is expected is the reference's metatype, so `T` is
  the reference (`self_reqs::class_metatype_arg`).
- A public protocol always declares the hidden items, so another module's class can conform;
  an imported protocol's items are rebuilt from its interface (`extern_self_reqs`).

A protocol with an initializer or static requirement has `any P` and `any P.Type`
(`exist_meta.rs`), and its initializer requirements may be `throws`, failable or `async`.
A struct's memberwise initializer meets an initializer requirement with its labels (a witness
`init` is synthesized in the conformance, `item.rs` `memberwise_witnesses`); a hierarchy's class
and `async` members work on `any P.Type` too.

## Static requirements and `async` initializers in a hierarchy

A static requirement (one whose type does not mention `Self`) of a protocol that a class of a
hierarchy conforms to is `where Self: Sized` in `P` (`proto_static_reqs`, so `dyn C__Class`
stays dyn-compatible), and the blanket `impl P for Rc<__T>` drops `?Sized` for such a protocol.
Each class's `impl P for X` and `impl P for Rc<dyn X__Class>` implement it by calling the
class's type member with the class's metatype, as `X.kind` does: the slot
`Root__Meta::kind(&X__Type)` for an overridable `class` member, the body otherwise
(`hier_static_reqs`). A stored `static let` or `static var`, the class's or a superclass's, is
read as written (`D.kind`). On `any P.Type` the hierarchy's `ClassType<dyn R__Meta>` calls the
same slot or body (`existential_meta_class_items`); a class of a hierarchy without a metatype
trait is its object's `Metatype<X>`, whose `impl P for X` has the statics. A static
requirement whose type mentions `Self`, or one met by a generic class, is an error.

In a protocol extension's method on an `any P`, `Self` is the type the value had when it became an `any P`, as in Swift: a
`Base` holding a `Sub` reads `Base`'s static members. An object made through the metatype
(`t.init(…)` with `t: any P.Type`, `type(of: x).init(…)`) becomes an `any P` of its own class:
`ClassType<dyn R__Meta>`'s initializers convert the `Rc<dyn R__Class>` with `__ts_any_P(self:
Rc<Self>)`, a provided method of `P` (`None`) that each object of the hierarchy overrides with
its own reference (`Rc<X>`, or `Rc<dyn X__Class>` for a class with subclasses).

An `async` initializer requirement of a hierarchy is met like a synchronous one: the hidden
`__ts_obj_` item is `async` and awaited where the reference's forwarders call it. A throwing one
runs the witness's body in an `async` closure (`async || -> Result<_, E> { … }`), so its `?` and
`return` stay its own, as the synchronous closure does. `async` method requirements returning
`Self` remain errors in a hierarchy.

## Also fixed

`let x: T? = try? f()` passed the optional expected type to the call, which then wrapped its
`Result` in `Some`; the call now gets the wrapped type.

Tests: `tests/run/class_self_results.swift`, `tests/run/protocol_extension_self_results.swift`,
`tests/fail/class_covariant_self.swift`, `tests/fail/class_self_requirement.swift`,
`tests/modules/packages/Builders`/`BuildersApp`, `tests/conformance/261_self_results.swift`;
for requirements: `tests/run/class_self_requirements.swift`,
`tests/run/class_self_requirements_hierarchy.swift`,
`tests/modules/packages/Duplicators`/`DuplicatorsApp` and a conformance program.

## Classes without a superclass or subclass

`Self` in a type lowered as `Self` (the Rust impl's type), which in a class is the object's
struct, not its reference: `func copy() -> Self { Self(v) }` and `func me() -> Self { self }`
were type errors in every class without a superclass or subclass, generic or not. In a class's
members `Self` is now the class's reference type (`Rc<C>`, `Rc<Box<T>>` with the class's own
type parameters), as it already was in a hierarchy (`lower/ty.rs`). `type(of: x).init(…)` of
such a class, which has no metatype trait, constructs the class: its dynamic type is its
static one (`tests/run/class_self_construction.swift`).

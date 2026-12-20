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
- A protocol requirement returning `Self` that a class conforms to: an error naming the class.
  The class's witness returns its reference, but the protocol's `Self` is the object's type
  (the class's struct). Supporting it needs a hidden requirement returning `Rc<Self>` that the
  references' impl forwards to, and its counterpart in a hierarchy's `impl P for
  Rc<dyn C__Class>`.

## Also fixed

`let x: T? = try? f()` passed the optional expected type to the call, which then wrapped its
`Result` in `Some`; the call now gets the wrapped type.

Tests: `tests/run/class_self_results.swift`, `tests/run/protocol_extension_self_results.swift`,
`tests/fail/class_covariant_self.swift`, `tests/fail/class_self_requirement.swift`,
`tests/modules/packages/Builders`/`BuildersApp`, `tests/conformance/261_self_results.swift`.

## Classes without a superclass or subclass

`Self` in a type lowered as `Self` (the Rust impl's type), which in a class is the object's
struct, not its reference: `func copy() -> Self { Self(v) }` and `func me() -> Self { self }`
were type errors in every class without a superclass or subclass, generic or not. In a class's
members `Self` is now the class's reference type (`Rc<C>`, `Rc<Box<T>>` with the class's own
type parameters), as it already was in a hierarchy (`lower/ty.rs`). `type(of: x).init(…)` of
such a class, which has no metatype trait, constructs the class: its dynamic type is its
static one (`tests/run/class_self_construction.swift`).

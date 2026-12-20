# Class type members: the leftovers of #553

[#346](346-class-member-overrides.md) gave a class hierarchy metatypes: a trait `C__Meta` per
class with a slot per overridable type member and per `required init`, a unit `C__Type` per
class, and type member bodies `__C__m(__meta, …)` that take the metatype they were called on.
#553 listed what it left out. This note says what was done, and what is still not done.

## Type members of extensions

Swift does not let a subclass override a member declared in an extension (without `@objc`,
which rustyswift does not have): `class method 'greet()' is declared in extension of 'Base' and
cannot be overridden`. rustyswift already gave that error. But `Self` in such a member is still
the class it was called on (`Right.describe()` with `describe` in `extension Shape` calls
`Right`'s overrides), and it was the extended class.

`Hierarchy::build` now adds the members of a class's extensions to `meta_members` with no slot,
so that they are lowered like the class's own type members: a body taking the metatype, called
with the metatype of the class named or held. `redirect_statics` leaves them alone.
`tests/run/class_extension_type_members.swift`, and a library's extension member called by a
client in `tests/modules/packages/GalleryApp`.

## Metatypes in closures

`types.map { $0.init() }`, with `types: [Shape.Type]`, needed its closure parameter annotated:
the element type of an Array of metatypes was not given to the closure. The closure parameter
hint (`crate_elem` in `lower/expr.rs`) now passes it on for metatypes too
(`tests/run/class_metatype_closures.swift`).

## Failable, throwing and `async` `required` initializers

A `required init` had a slot only when it was neither failable nor throwing nor `async`. Its
slot (`meta_init_slots`) now returns the class's object in what the initializer returns:
`Option<Rc<dyn C__Class>>` for an `init?`, a `Result` for one that `throws`, and a boxed future,
`Pin<Box<dyn Future<Output = …> + '_>>`, for an `async` one (a trait with an `async fn` is not
dyn-compatible). Each subclass's implementation calls its own initializer and converts its
`Rc<Sub>` into the slot's type (Rust coerces a returned `Rc`, but not one inside an `Option` or a
`Result`). A call through a metatype, `t.init(size: 3)`, is lowered by the ordinary construction
path, with the slot as its callee, so that `try`, `await` and `?` apply as they do to a static
call. Its type is optional when the initializer is failable (`lower/tyenv.rs`).

On the way, `async` initializers in general were fixed: a construction of a class or struct with
an `async` initializer is awaited, and `await super.init(…)` (and `try await`) is recognized as
the super call of a designated initializer. And a generic designated initializer of a class with
subclasses now compiles (its part function's type arguments were short), and is inherited by a
subclass that declares no initializer, as Swift's rule 1 says
(`tests/run/class_generic_inits.swift`).

A generic `required init` has no slot (it would not be dyn-compatible). Calling it on a class
works; calling it through a metatype value is an error: `constructing an object through a
metatype with a generic 'required' initializer is not supported in rustyswift yet`
(`tests/fail/metatype_generic_required_init.swift`).

`tests/run/class_required_init_effects.swift`, `tests/conformance/260_class_type_members.swift`
and `GalleryApp` (a library's failable and `async` `required` initializers called through a
client's metatypes).

## Overriding an `async` `class func`

An `async` `class func` is now a slot like a synchronous one, returning a boxed future:
`fn load(&self) -> Pin<Box<dyn Future<Output = String> + '_>>`. Each class's implementation is
`Box::pin(async move { Y::__Y__load(&X__Type).await })`, and a call through a metatype awaits
the slot's future as it awaited the body. A library's `open class func … async` is overridden by
a client's subclass the same way (`GalleryApp`). `tests/run/class_async_type_members.swift`.

The future borrows only the metatype (`'static`), so an `async` `class func` with an `inout`
parameter has no slot; overriding one is an error: `overriding the `async` `class func` `bump(_:)`
with an `inout` parameter is not supported in rustyswift yet`
(`tests/fail/class_type_member_unsupported.swift`).

## Not done

- **Overriding a generic `class func`.** Its slot would be a generic trait method, which a trait
  object cannot have. The erasure of [#423](423-open-generic-methods.md) (a protocol-constrained
  type parameter passed as a boxed protocol value) could give it a slot, with the same limits;
  until then it is an error: `overriding the generic `class func` `pick(_:)` is not supported in
  rustyswift yet`. Calling a generic `class func` works, with a dynamic `Self`.
- **Type members in generic class hierarchies.** A hierarchy with a generic class has no
  metatypes (`Hierarchy::meta_classes`): `C__Meta` would need the class's type parameters, and
  `C.Type` would be `ClassType<dyn C__Meta<T>>` for each `T`. Overriding a `class` member there
  is an error, `overriding the class method `m()` in a generic class hierarchy is not supported
  in rustyswift yet`; calling one works, statically.
- **`-> Self` results.** A method or type member returning `Self` returns the declaring class's
  type, not the subclass's, so `let t: Triangle = Triangle.make()` with `make` declared in
  `Shape` is a type error (and so is `Triangle().copy()` with an instance method). This is not
  special to type members: the result would be downcast to the class named at the call.

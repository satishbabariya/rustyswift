# A client's override of a library class's `open` generic method (#423)

A generic method of a class with subclasses dispatches through a closed-world entry in `C__Ext`:
it downcasts the object to each class of its crate that overrides the method
([generic and `async` methods](346-generic-async-methods.md)). A library is compiled before its
clients, so a client's override was never called, and overriding such a method from another
module was an error. #423 listed three options: an erased slot with `dyn Any` arguments,
a slot restricted to type parameters constrained by dyn-compatible protocols, or keeping the
error. This note implements the second.

**The shape.** An `open` generic method has a slot when each of its type parameters
- is constrained by exactly one protocol, inline or in the `where` clause: either
  `CustomStringConvertible`, or a protocol of the class's own module whose `any P` exists and
  can conform to `P` (no `Self`, static, generic, `async`, initializer, subscript or
  associated-type requirement, no closure in a requirement's signature, refining nothing but
  `CustomStringConvertible`), and
- is only the whole type of parameters passed by value (`_ t: T`, not `[T]`, `T?`, `inout T`
  or the result).

The method itself is not `async`, and takes and returns no closure or `some` type.
`gen_plan` decides this from the declaration, so a library and its clients agree. A method of
another shape keeps the closed-world entry, and a client's override of it is an error that names
the reason (`its result's type mentions its type parameter `T``).

**The erased argument.** The issue suggested a slot taking `&dyn P`, with the bodies
instantiated at `T = dyn P` (`?Sized`). The bodies take `T` by value with RustySwift's implicit
`Clone + 'static` bounds, so that would mean lowering a second form of every body. Instead the
slot takes a value that satisfies the bounds itself:
- for `T: P`, `any P`, which is `Box<dyn P>`. It is `Clone` through the protocol's existing
  `__TsClone_P` glue, and the protocol's module now also emits `impl P for Box<dyn P>`,
  forwarding each requirement to the object (`&mut **self` for a `mutating` one). That impl is
  emitted only for the protocols an `open` generic method of the module uses (`erased_protos`),
  so other programs lower as before;
- for `T: CustomStringConvertible`, the runtime's `AnyDescription`, an `Rc` of the value that is
  `Display`, `SwiftDescription` and `Clone` (an existential `any CustomStringConvertible` does not
  lower yet).

**Lowering.** For such a method `m` that dispatch class `C` declares:
- `C__Class` has a slot `__ts_gen_m(&self, t: Box<dyn P>, …) -> R`, whose default calls `C`'s
  body `self.__C__m(t, …)`, with `T = Box<dyn P>`;
- the entry `m<T: P>` in `C__Ext` calls the slot with each erased argument boxed:
  `self.__ts_gen_m((Box::new(t) as Box<dyn P>), …)`, with no downcasts;
- each concrete class implements the slot as any other, calling the nearest body. A client reads
  the slot from the library's interface (`extern_hier_class`), so its classes override it, and
  calls in the library reach their bodies.

Only `open` methods change, as for `async` methods: programs without `open` generic methods lower
as before. Since a slot needs no downcast, an `open` method also lifts the restriction on a
subclass that fixes a type parameter the method uses (`IntBox: Box<Int>`).

**What differs.** The bodies run with `T` bound to the erased type, so code that asks for the
parameter's type (`T.self`, `type(of: t)` printed) sees the erased type. Each call boxes its
erased arguments.

**Tests:** `tests/run/inheritance_open_generic` (each shape in one module, a generic class, a
`mutating` requirement through `any P`), `tests/modules/packages/CopiersApp` (a client's overrides
called from the client and from the library) and `BadCopiersApp` (a shape without a slot).

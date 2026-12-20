# Generic and `async` methods in class hierarchies (#346)

A dispatch trait (`Animal__Class`) is used as `dyn Animal__Class`, so it cannot have generic or
`async` methods. Until now, such a method in a class with subclasses, or overridden in one, was an
error. Now they work, and Swift's dynamic dispatch holds.

**The choice.** Two shapes were on the table:
- one erased slot per method (`&dyn Any` arguments, downcast in the bodies);
- monomorphic forwarding over the classes the crate knows.

A generic body uses its parameters' constraints, which an `Any` loses, and a boxed future would
still need the erased form for generic `async` methods. So this change uses the second shape,
as a closed-world dispatch on the object's class.

**Lowering.** For a class `C` with subclasses:
- **The extension trait.** Its generic and `async` methods go in an extension trait,
  `trait C__Ext: C__Class`, with a blanket `impl<__X: ?Sized + C__Class> C__Ext for __X`. It
  covers trait objects, references (`Rc<…>` through the `C__Class` blanket of `Rc`) and
  `T: C`.
- **Bodies.** Each class's body is `__C__m`, in its own extension trait, or inherent on a leaf,
  as other bodies are.
- **The entry.** The class that declares the method gets an entry `m` in `C__Ext`. It downcasts
  the object to each class of the crate that overrides `m`, most derived first
  (`ts_downcast_dyn::<dyn D__Class, _>`, or `ts_downcast::<Leaf, _>`). It calls the first match's
  body, and falls back to `C`'s own. An `async` entry awaits the body it calls.
- **Unchanged.** `super.m()` calls the superclass's body as before, and calls on any receiver
  reach the entry through ordinary method resolution.

The classes that match an object are all its own ancestors (or its class), which form a single
chain, so the most derived match is the nearest override, as in Swift's dispatch. This holds
with classes between them that do not override, and across branches: the run test has a
4-level chain where levels 2 and 4 override, and a branch whose override is deeper than its
sibling's.

The dispatch costs one downcast per overriding class, only for these methods. Classes without
such methods lower as before.

**Still errors**, each saying so:
- a generic or `async` method of a generic class in a hierarchy (the extension trait would need
  the class's parameters). Now supported ([below](#generic-classes)), except an override, in a
  subclass that fixes the class's parameters, of a generic method that uses them;
- one that meets a protocol requirement (the `impl P` would need the same dispatch). Now
  supported ([below](#protocol-witnesses));
- a client's override of a library class's generic method. The library's entry knows only the
  library's classes, so it would call the library's body. A client's subclass that does not
  override the method works (`tests/modules/packages/CopiersApp`, `BadCopiersApp`). A client can
  override an `open` `async` method ([below](#open-async-methods-across-modules));
  now also an `open` generic method of a common shape
  ([#423](423-open-generic-methods.md));
- a member returning a `some` type.

**Parser.** `await super.m()` parses: `super` can follow the contextual `await`.

**Tests:** `tests/run/inheritance_generic_async_methods`, `tests/fail/inherit_unsupported`, and
`tests/modules/packages/CopiersApp` and `BadCopiersApp`.

## `open` `async` methods across modules

A client's override of a library's `async` method was an error, like a generic one: the
library's entry downcasts only to the library's classes. An `async` method without generics of
its own can do better, because its future can be boxed, and a method returning
`Pin<Box<dyn Future<Output = R> + '_>>` is dyn-compatible.

**Lowering.** For an `open` `async` method `m` (no generics, no `impl` type in its signature) that
dispatch class `C` declares (since [generic classes](#generic-classes), every `async` method):
- `C__Class` has a slot `__ts_async_m(&self, args…) -> Pin<Box<dyn Future<Output = R> + '_>>`,
  whose default is `Box::pin(self.__C__m(args…))`;
- the entry `m` in `C__Ext` is `self.__ts_async_m(args…).await`, with no downcasts;
- each concrete class implements the slot as any other, with the nearest body boxed:
  `Box::pin(self.__D__m(args…))`.

A client reads the slot from the library's interface (`extern_hier_class`), so its classes
override it in their `impl C__Class`, and calls in the library reach their bodies. A generic
method, and an `async` method that is not `open`, keep the closed-world entry: no other module
can override them. Only `open` methods change, so programs without `open` lower as before.

**Tests:** `tests/run/inheritance_open_async`, `tests/modules/packages/CopiersApp` (a client's
hierarchy overriding a library's `async` method, called by the library too), `BadCopiersApp`
(the generic override, still an error).

## Generic classes

A generic or `async` method of a generic class in a hierarchy was an error: the extension trait
would need the class's parameters. Now:

- **`async` methods** without generics of their own get the boxed-future slot of the previous
  section, in every dispatch class and not only for `open` methods: a slot of `Box__Class<T>`
  needs no downcast, so a subclass that fixes `T` (`IntBox: Box<Int>`) overrides it like any
  slot. The client reads every such slot from the interface, since the library makes one for
  each `async` method.
- **The extension trait** has the class's generics: `trait Box__Ext<T: …>: Box__Class<T>`, with
  `impl<__X: ?Sized + Box__Class<T>, T: …> Box__Ext<T> for __X`.
- **The entry of a generic method** downcasts to each overriding class named with the entry's
  parameters (`ext_downcast_args`): `dyn Labeled__Class<T>` for `class Labeled<T>: Box<T>`, and
  `IntBox` when it overrides a method whose signature does not mention `T`. Each of the
  subclass's parameters must be passed to the class as is, and each parameter the method's
  signature mentions must be one of the subclass's, so the subclass's body has the entry's
  signature.

**Still an error:** an override in a subclass that fixes a parameter the method uses
(`override func pair<U>(_ u: U) -> (Int, U)` in `IntBox: Box<Int>`), or passes it inside another
type (`Wrap<E>: Box<[E]>`), or adds a parameter of its own (`Pair<A, B>: Box<A>`). The entry
would have to convert its arguments and result from `T` to `Int`, which it knows only at run
time.

**Tests:** `tests/run/inheritance_generic_class_methods`, `tests/fail/inherit_unsupported`,
`tests/modules/packages/BoxesApp` (a library's generic and `async` methods of a generic class,
called by the library, and a client's override of the `async` one).

## Protocol witnesses

A generic or `async` method of a class in a hierarchy that meets a protocol requirement was an
error. The protocols a class adopts are supertraits of its dispatch trait, and the protocol's
method is the member's slot. A protocol with a generic or `async` requirement is not
dyn-compatible, though, so it cannot be a supertrait of `C__Class`. Such a protocol (a
*static protocol*, `static_protocol`, also when a protocol it refines has such a requirement)
now takes another path:

- **It is not a supertrait.** The members that meet its requirements are ordinary members:
  slots, or entries in `C__Ext` for generic and `async` ones. `slot_alias` renames them
  (`ts_Base_load`), as for #378, so that a call on a class value is not ambiguous with the
  protocol's method. A call on a class value uses the alias, and a call on `T: P` uses the
  protocol.
- **The conformance.** Each concrete class implements `P` with every requirement calling, on the
  object, the member that dispatches it: the alias, a leaf's own method, or a stored property's
  getter body (`hier_static_protocol_impls`). A class with subclasses also gets
  `impl P for dyn C__Class`. An `async` requirement awaits.
- **References.** The protocol's forwarder `impl<__T: ?Sized + P + Class> P for Rc<__T>` is
  bounded by `ClassObject` instead of `Class` when a class of a hierarchy conforms to the
  protocol, or when the protocol is public. Then it covers `Rc<dyn C__Class>` too, and a client
  needs no impl for `Rc<…>`, which the orphan rule would refuse for a library's protocol.
  A generic requirement no longer blocks this forwarder. It still blocks an existential
  (`any P`) and class-constrained protocols. So a class without a hierarchy now conforms to such
  a protocol through `Rc<C>` too.

**Tests:** `tests/run/inheritance_static_protocols`. It covers a 3-level chain with `async`,
generic, plain and property requirements, a protocol adopted by a subclass for members its
superclass declares, a leaf's own witnesses, a generic class, and a class without a hierarchy.
`tests/modules/packages/CopiersApp` covers a library's class adopting such a protocol, the
client's subclasses passed to the library's generic function.

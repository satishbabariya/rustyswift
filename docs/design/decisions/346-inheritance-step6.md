# Class inheritance, step 6: libraries and `open` (#346)

This is step 6 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
sections 6.3 and 10). It needs step 2 (dispatch classes) and not step 5, so it was done in
parallel with step 5.

**`open` is an access level.** The parser treats `open` like `public` for visibility (a
declaration with `open` and no access modifier is `public`) and still records it as a
subclassing modifier. The "`open` is not supported" errors are gone. Swift's declaration errors
for it are new:
- "only classes and overridable class members can be declared 'open'; use 'public'": on a
  struct, an enum, a function, a static, `final` or `init` member, a `final` class or an actor;
- "'let' properties are implicitly 'final'; use 'public' instead of 'open'";
- "superclass 'B' of open class 'C' must be open", for a superclass in the same module.

**Kinds.** An `open class` was already a dispatch class (`Hierarchy::kind`, step 1). An `open
class` with no subclass in its module now goes through the hierarchy passes as well:
- `subscripts_to_methods` and `synthesize_inits` take the open classes along with the classes
  that have a superclass or subclasses;
- `virtualize_overridden_stored` also makes every stored `open var` of an `open class` virtual.
  A client may override it, and the library cannot know whether one does.

None of this touches a program without `open`, so the lowering-identity check holds.

**One view of the library's classes.** The interface (`lib<name>.rustyswiftmodule`) is the library's
source text, before the passes. A client must see the library's classes as the library compiled
them:
- their inherited inits;
- the subscript methods `__subscript_get_A0`;
- the virtual properties `__stored_p`.

`inherit::rewrite_with_externals` therefore runs the four passes over the client's items and
the interfaces' items together, then splits them back. The library's items come out as the
library's own compilation made them, since the library's hierarchy is entirely its own. A
client class finds its library superclass, for example to inherit its inits or `super[i]`. Only
diagnostics in the client's own items are kept. The libraries' overload renaming (#301) moved
after the passes, where it is in the library's own pipeline.

**Lowering a client subclass** (`lower/hier.rs`).
- `class Cat: Animal` with `Animal` from a library lowers like a subclass in the same module.
  Its storage embeds `Animal__Fields`, and its init calls `Animal::__part_init…`.
- The end-of-crate impls (`hier_impls`) need each ancestor's slots (to override them in
  `impl Animal__Class for Cat`) and bodies (to forward to a library subclass's override, for
  `class Parrot: Bird` where `Bird` overrides `speak`).
- For a library ancestor, `extern_hier_class` builds these from the interface. It lowers the
  members' signatures with empty bodies, in the class's context, and keeps no diagnostics.
- An ancestor from a library is always an `open class`, so it is a dispatch class there.
  Every instance member has a body `__C__m`, and the members without `override` are slots.

**Closure members** (#360). The library erases the closure parameters of its dispatch traits'
methods (`__dyn_m`, `lower/dyncompat.rs`), because its classes are used as `dyn` there.
`extern_hier_class` also keeps the signatures of a library ancestor's slots and bodies, and the
erasure pass erases the client's impls of that trait the same way. An override of
`open func perform(_ act: (String) -> String)` in a client works, and so does its
`super.perform(act)`.

**Protocols and printing** (step 5). `extern_hier_class` follows `hier_class_item` for
these too. A member that witnesses a protocol requirement of the class's chain has a body and
no slot, a stored property that witnesses a property requirement has a getter body, and a
conformance to `CustomStringConvertible` gives the class its `description`. A client subclass
then gets `impl P for Cat` and its printed form from the library class's conformances.

**Exports.**
- `Animal__Class`, `Animal__Fields`, the bodies (trait default methods) and the part functions
  are `pub` when the class is `public` or `open`.
- The part functions of a public class get `#[doc(hidden)]`.
- The proposal wanted private fields in `Animal__Fields`. They follow the class's visibility
  instead, as a plain class's fields do ("a class's stored properties are exported with the
  class", modules.md).

**Swift's access rules**, checked in `inherit::check`, which knows the imported classes:
- "cannot inherit from non-open class 'Dog' outside of its defining module";
- "overriding non-open instance method outside of its defining module", and the same for a
  property or a subscript, when the overridden member's nearest declaration is in a library and
  is not `open`. An `override init` is not affected, as in Swift.

**A fix found on the way.** Subscripting the element of a `for x in borrow xs` loop over a
class of a hierarchy (`x[0]`) did not compile. The receiver was `Deref::deref(&x)` on an
`&Rc<dyn C__Class>`. For a class of a hierarchy it is now `Rc::as_ref(&x)`, which takes both an
`Rc` and a borrowed one. Plain classes, `self` and `inout` parameters keep `Deref::deref`.
Subscripting a `borrowing` parameter of a dispatch class (`&dyn C__Class`) did not compile before
this change and still does not (#379).

**Tests.**
- `tests/modules/packages/Zoo` and `ZooApp` cover:
  - overrides of methods, computed properties, an `open var` (with observers), a subscript and a
    method that takes a closure;
  - `super`;
  - a deinit after the library's;
  - two client levels below a library subclass;
  - library functions that dispatch to client overrides.
- `Bank` and `BankApp` cover initializers: inherited designated and convenience inits,
  `required`, `try super.init`, and an `open var` overridden with a computed property.
- `Pets` and `PetsApp` cover a library class's protocol conformances and `description` in a
  client subclass, with casts (`as?`, `is`) and a `T: Pet` constraint.
- `BadZooApp` covers the access errors.
- `tests/run/inheritance_open` covers `open` in one module, and `tests/fail/inherit_open_errors`
  covers the declaration errors.

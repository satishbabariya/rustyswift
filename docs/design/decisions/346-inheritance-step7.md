# Class inheritance, step 7: generic classes in hierarchies (#346)

This is step 7 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
section 11). A generic class can now be a superclass (`class Box<T>`) or a subclass. A subclass
names its superclass's arguments (`class IntBox: Box<Int>`), passes on its own parameters, maybe
reordered (`class Sub<T>: Box<T>`, `class Flip<A, B>: Pair<B, A>`), or is generic under a plain
class (`class Wrapper<T>: Base`).

**The arguments of an ancestor.** `inherit::Hierarchy` records each class's type parameters
(`generics`) and its superclass's type arguments (`super_args`, from the inheritance clause).
`ancestor_args(c, a)` composes them up the chain. It gives the arguments of ancestor `a` in
terms of `c`'s own parameters: for `class Deep: Sub<String>` and `class Sub<T>: Box<T>`, `Box`'s
arguments are `[String]`. Everything below goes through it:
- `check_members` compares an override with its ancestor's member as the subclass sees it.
  `override func get() -> Int` in `IntBox` overrides `func get() -> T` in `Box`.
- `synthesize_inits` gives an inherited init the substituted parameter types.
- tyenv types an inherited member on a subclass value. `ib.value` is `Int`, and
  `m.value = "x"` on a `Box<String?>` subclass wraps the value in `Some`. `owner_subst` finds
  the ancestor that declares the member and uses that ancestor's substitution, so a reordering
  subclass (`Flip`) gets the right types too.

**Lowering** (`lower/hier.rs`). A generic class's lowered generics get a `'static` bound, as a
plain generic class's do, because `TypeId` and `Rc<dyn …>` need it. Its items carry its
parameters:
- `struct Box<T>`, `Box__Fields<T>`, `trait Box__Class<T>`, `Rc<dyn Box__Class<T>>`.
- An ancestor's parts are spelled with the arguments as the class sees them:
  `struct IntBox { __f_Box: Box__Fields<i64>, … }`, `trait Sub__Class<T>: Box__Class<T>`,
  `impl Box__Class<i64> for IntBox`, and `__part_init…<__S: Sub__Class<T>, __F: FnOnce(
  Box__Fields<T>, Sub__Fields<T>) -> Rc<__S>>`.
- A slot that a subclass overrides is copied from the ancestor's trait into the subclass's impl,
  so its signature is rewritten with the arguments (`TySubst`): `fn get(&self) -> T` becomes
  `-> i64` in `impl Box__Class<i64> for IntBox`. A witness of a protocol requirement is rewritten
  the same way.
- The end-of-crate impls take the class's generics as text (`HierClass::generics_text`,
  `params_text`). These are the `Drop`, `Class`, `Display`, protocol, subscript and blanket
  `Rc<__X>` impls.
- `Box__Fields<T>` has a `PhantomData<(T,)>` field, `__ts_params`. A class whose own fields do
  not use a parameter that only a subclass uses (`class Named<B>: Pair<String, B>` adds no
  field) would otherwise not compile.
- A generic class prints its arguments, as a plain generic class does
  (`main.Box<Swift.Int>`). A concrete subclass prints its own name (`main.IntBox`).

**Types and casts.**
- `Box<Int>` is `Rc<dyn Box__Class<i64>>`. A bare `Box` in its own members is `Box<T>`.
  Elsewhere its arguments are left to inference (`_`).
- An upcast (`let b: Box<Int> = IntBox()`, an argument, an array element) is
  `x as Rc<dyn Box__Class<_>>`. The arguments are inferred from the source class's one impl.
  They are not taken from the expected type, which may name a callee's own parameters
  (`func first<T>(_ b: Box<T>)`).
- A downcast needs the arguments: `x as? Box<Int>` asks for `TypeId::of::<dyn Box__Class<i64>>()`,
  which `ts_cast` of every subclass of `Box<Int>` answers. `x as? Box` without arguments is Swift's
  error, "generic parameter 'T' could not be inferred in cast to 'Box'".
- `T: Box<Int>` is `T: Box__Class<i64>`. `T: Box` is Swift's error, "reference to generic type
  'Box' requires arguments in <...>".
- A `borrowing Box<Int>` parameter is `&dyn Box__Class<i64>`.

**Libraries.** A library's generic hierarchy works for its clients: `Box<Int>` from the library,
its subclasses, casts and printing. A client's subclass of a library's generic class is an
error for now: "subclassing the generic class 'Box' of another module is not supported in
RustySwift yet". `extern_hier_class` would need the library class's generics and its arguments in
the impl shapes above. The same error covers a generic client class under a library class.

**Still errors** (each saying so; the first two and the library case above are implemented
since, see [generic hierarchies](346-inheritance-generic-leftovers.md)):
- a `where` clause on a generic class in a hierarchy. The clause would have to be repeated on the
  trait, the storage and every impl;
- `Equatable` or `Hashable` on a generic class in a hierarchy. The `PartialEq` and `Hash`
  impls of `class_eq_impls` are not generic;
- generic members of a class in a hierarchy, as before (a dispatch trait must be
  dyn-compatible).

**Lowering identity.** A program without inheritance lowers as before. The tyenv change returns
the same substitution as before for a type that is not in a generic hierarchy.

**Found on the way, not changed here:**
- A literal argument for a parameter of a generic type's parameter type (`Box<Double>`'s
  `put(_ v: T)` called as `put(4)`, or `Box<String?>(value: "a")`) is not given the argument's
  type. This happens for generic structs and plain generic classes too.
- A downcast from `any P` to a class with subclasses (`d as? Sub` with `d: any Describable`)
  does not compile. This happens for non-generic hierarchies too.

**Tests.**
- `tests/run/inheritance_generics` covers:
  - inherited members typed with the subclass's arguments;
  - `super` calls;
  - dispatch through `Box<Int>` in arrays and generic functions;
  - `T: Box<Int>`;
  - casts to generic classes from `AnyObject` and from a superclass;
  - a protocol adopted by the generic root;
  - printing;
  - a reordering subclass and a generic subclass of a plain class.
- `tests/fail/inherit_generic_errors` covers the errors above.
- `tests/modules/packages/Boxes` with `BoxesApp` covers a library's generic hierarchy used by a
  client. `BadBoxesApp` covers the subclassing error.
- `tests/fail/inherit_generic_subclass` (the old "not supported" error) is gone.

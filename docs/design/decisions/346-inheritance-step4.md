# Class inheritance, step 4: properties, subscripts, statics (#346)

This is step 4 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
section 10, and sections 3.1 to 3.3). Like step 3, most of it is AST passes in `inherit.rs`.
They run after `inherit::check` and before overload renaming and indexing, and only on a file
that has a hierarchy. Plain classes are never touched, so the lowering-identity check still
holds.

**`super.p = v`, `super.p op= v`** (`lower/hier.rs`, `super_assign`).
- On a computed property, this is the assignment to `self.p` with the superclass's bodies,
  `__Owner__p` and `__Owner__ts_set_p`, in place of the dispatched accessors.
- The right side is evaluated first, into a local, so its own `self.p` reads stay dynamic.
- Inside the override's own accessors, `self.p` there is the property, not its storage.
- On a stored property, it is a plain `self.p` assignment, since the storage is the same.
- `super.m = v` on a method is Swift's "cannot assign to value: 'm' is a method".

**Overriding a stored property** (`virtualize_overridden_stored`). The proposal had trait methods
`__get_name` / `__set_name` whose defaults read the field. The pass does the same thing in
Swift terms, so all the computed-property machinery (slots, overrides, `super`) applies
unchanged:
- In the declaring class `A`, `var p: T = v` becomes the storage `var __stored_p: T = v` plus an
  overridable computed `var p: T { get { self.__stored_p } set { self.__stored_p = newValue } }`.
- `T` is the declared type, or that of a literal or constructor initializer. Otherwise there is
  an error asking for the type.
- In `A`'s designated initializers, `p` and `self.p` are renamed to the storage. This matches
  Swift, which sets a property directly in its own class's initializers, without dispatch or
  observers. Parameters shadow the bare name.
- Convenience initializers are not renamed (they come after `self.init`). We have not checked
  this case against a Swift toolchain (#5), and no test depends on it.
- An override with observers becomes a computed override:
  ```
  get { super.p }
  set { let oldValue = super.p; do { willSet } ; super.p = newValue; do { didSet } }
  ```
  `oldValue` is bound only when `didSet` names it, and explicit parameter names are kept.
  Several levels of observers therefore run as in Swift: the subclass's `willSet`, then the
  superclass's observers, then the subclass's `didSet`.
- The diagnostics and runtime labels show `__stored_p` as `p`.
- A `weak`/`unowned` overridden property is an error for now.

**Subscripts** (`subscripts_to_methods`). The proposal only listed subscripts for this step.
- Each subscript of a hierarchy class `A` becomes methods:
  - `__subscript_get_A0(i) -> R`;
  - `__subscript_set_A0(i, newValue)`.
- These are ordinary members, so they get dispatch slots and bodies like any method.
- An `override subscript` with the same labels and types overrides those methods.
- Every class from `A` down keeps a forwarding subscript (`get { self.__subscript_get_A0(i) }`).
  The lowering (`hier_subscript_impls`) turns it into `SubscriptGet` / `SubscriptSet` impls on
  `dyn C__Class`, or on `C` for a leaf, which call the slot.
- In a subclass, `super[i]` and `super[i] = v` call the superclass's methods.
- `self[i]` in a dispatch class's member goes through `self.__self_C()`.
- Generic and static subscripts in a hierarchy are still errors.
- The diagnostics show the methods as `subscript`.

**Statics.**
- `Sub.make()`, `Sub.count` and `Self.make()` (in `Sub`) are renamed by `redirect_statics` to
  the nearest superclass that declares the member. This uses the `file_private` renamer with a
  new hook.
- A bare `make()` inside `Sub`'s static members resolves in the lowering (`implicit_base`) to
  `Base.make()`.
- Overriding a `class func` stays an error (it needs metatypes), as step 1 already reported.

**`final` members.** The step-1 checks already reject overriding a `final` member. The member
stays a dispatch slot. The proposal's inherent-only `final` members are an optimization that
changes nothing observable, so it is left out. It could later let `final` members be generic or
take closures (#360), before #360 erased closure members.

**Found on the way: #366.** A mutating access below a computed property with a setter
(`s.p.append(x)`, `s.p[i] = v`) mutates a temporary. This is true on every type, not only in
hierarchies. A stored property that a subclass overrides is a computed property, so it has the
same gap. #366 fixed it (`lower/writeback.rs`).

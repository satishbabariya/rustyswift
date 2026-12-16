# Class inheritance, step 2: layout, dispatch, `super`, upcasts, initializers (#346)

This is step 2 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
section 10). The lowering is `lower/hier.rs`; `class.rs` hands a class over to it when
`Hierarchy::kind` is not `Plain`. A plain class takes the old path, and the lowering-identity
check (`tests/lowering/same_as_base.sh`) still finds every program without inheritance
lowered byte for byte as before.

**What works.** A superclass, `override` of methods and computed properties, `super.m()` and
`super.p`, `super.init(…)` (failable and throwing included), dynamic dispatch from any member and
from a superclass's `init` after its allocation, `deinit` chains, upcasts at coercion sites
(annotated `let`/`var`, assignment, arguments, returns, array elements, `?:` branches, into
`T?`), the class join of array literals and `?:` (`[Dog(), Cat()]` is `[Animal]`, and two
unrelated classes give Swift's "heterogeneous collection literal" error), `borrowing Animal`
parameters (`&dyn Animal__Class`, argument `&*x`), `self` as a value and in closures
(`[weak self]` included), `===`, `weak var p: Animal?`, `as?`/`as!`/`is` to a leaf or plain
class, `AnyObject`, and printing (`main.Dog`).

**Differences from the proposal's text** (the representation is the proposal's):
- **Body functions are default methods of the class's trait** (`fn __Animal__speak(&self)`),
  not free generic functions `Animal__speak<S: ?Sized + Animal__Class>(this: &S)`. They are
  equivalent: a default method is generic over `Self: ?Sized`. The member's lowering then needs
  no `self` → `this` rewrite, and `super.speak()` is `self.__Animal__speak()`. In a leaf, the body
  of an override is an inherent method.
- **Accessor names** are `__f_Animal()` and `__self_Animal()` (proposal: `__animal()`,
  `__self_animal()`), and the field-struct fields are `__f_Animal`: the class name is kept as
  written, so two classes never collide after lowercasing.
- **The constructor of a class with subclasses returns `Rc<dyn Animal__Class>`**, not
  `Rc<Animal>`. Every expression whose Swift type is `Animal` then has the same Rust type, so
  `var a = Animal(…); a = Dog(…)` needs no annotation. The part function is still called with the
  concrete class (`Self::__part_init__name::<Animal, _>(…)`), and the constructor upcasts its
  result (inside the `Option`/`Result` of a failable or throwing init).
- **The part function's closure is a named generic** (`__F: FnOnce(Animal__Fields, …) -> Rc<__S>`)
  rather than `impl FnOnce`, so the constructor can name `__S` with a turbofish.
- **`super.init(…)` must be a statement of the designated init** (optionally `try`), not nested
  in another expression. Swift allows it anywhere on every path; real code calls it as a
  statement.

**Errors until a later step** (each one names the proposal, never a rustc type):
- no designated init in a subclass (inherited inits) and a missing `super.init` (the implicit
  `super.init()`): step 3;
- subscripts and property observers in a hierarchy: step 4;
- protocol conformances in a hierarchy, and casts to a class with subclasses: step 5;
- `open`: step 6;
- generic classes in a hierarchy, as a superclass or as a subclass: step 7.

A member of a class in a hierarchy that is generic, `async`, takes a closure or returns one
(`impl Trait`) is an error too: the dispatch trait must stay dyn-compatible. Protocols have the
same limit today (a requirement taking a closure makes `any P` fail); a follow-up issue tracks
both.

**Diagnostics.** The rewriter prints `dyn Animal__Class` as `Animal` (`Rc<dyn …>`, `[…]`,
`borrowing …`), `Animal__Fields` as `Animal`, a body `__Animal__speak` as `Animal.speak` and a
part function `__part_init__name` as `init(name:)`.

**Tests.** `tests/run/inheritance_{basics,dispatch,inits,upcasts}` (expected output written by
hand: no Swift toolchain is available, #5) and `tests/fail/inherit_*`.

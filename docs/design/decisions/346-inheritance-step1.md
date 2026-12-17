# Class inheritance, step 1: hierarchy, declaration checks, lowering identity (#346)

This is step 1 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`, section 10).

**Hierarchy.** `inherit.rs` builds `Hierarchy`, which the index holds as `Index::hierarchy`. It
records each class's superclass, its subclasses, and whether it is `final` or `open`:
- The superclass is the first entry of the inheritance clause that names a class, including
  classes of imported interfaces.
- `Hierarchy::kind` classifies a class as one of:
  - `Plain`: no superclass, no subclass, not `open`. Lowered as before.
  - `Dispatch`: has a subclass, or is `open`.
  - `Leaf`: has a superclass, but no subclass.

  The lowering starts using the kind in step 2.

**Checks.** `inherit::check` runs on the combined file before overload renaming, so names are
still as written. It reports Swift's errors:
- **Inheritance clauses:**
  - "superclass 'B' must appear first in the inheritance clause"
  - "multiple inheritance from classes 'A' and 'B'"
  - "inheritance from a final class 'B'"
  - "'A' inherits from itself"
  - "non-class type 'S' cannot inherit from class 'B'"
  - "actor types do not support inheritance"
- **`override`.** A member matches an ancestor's when it has the same kind and name, and for
  methods, inits and subscripts also the same labels and parameter types. The nearest ancestor
  wins; an init matches only the direct superclass's. The errors:
  - a missing or extraneous `override` ("… does not override any … from its superclass",
    "overriding declaration requires an 'override' keyword");
  - "cannot override with a stored property 'x'";
  - overriding a `final` member;
  - an override declared in an extension, or of a member declared in one;
  - a changed property type;
  - a read-only override of a mutable property;
  - overriding a static or `class` member (RustySwift has no metatypes).
- **A different return type** is reported as not supported in rustyswift. That is a covariant
  override, #350.
- **Misplaced modifiers:** `required` on a non-init, and `override`/`required` outside a class.

A hierarchy that passes these checks is still rejected when it is lowered, with the existing
"class inheritance is not supported in RustySwift" error. `super` remains a parse error, now
"`super` is not supported in RustySwift yet". `required init` in a class is accepted, and is a no-op
until step 3. `open` remains an error until step 6.

**Lowering identity (section 7).** `tests/lowering/same_as_base.sh [BASE]` builds the base
revision's compiler once under `target/lowering-base/` and lowers every program with both
compilers (`--emit-ast-debug`, metadata only). The corpus is `tests/run`, `tests/fail`,
`tests/conformance`, `examples` and the no-ICE corpus. Then:
- It requires the lowered Rust and the diagnostics to be identical. The diagnostics are compared
  as a sorted list, because rustc emits them in no fixed order.
- Programs that use inheritance are skipped. Once the base compiler accepted inheritance, its
  diagnostics no longer found them all, so this is now decided from the source; see
  [the lowering check note](346-inheritance-lowering-check.md).
- CI runs the check on pull requests from `*inherit*` branches, against main's tip, and every
  step of the series must pass it.
- Checked against an older base, the script reports the lowering changes made in between, so it
  does detect drift.

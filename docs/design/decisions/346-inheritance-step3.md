# Class inheritance, step 3: initializer rules (#346)

This is step 3 of the class-inheritance plan (`docs/design/proposals/class-inheritance.md`,
section 10, and section 4 for the rules).

**Where.** `inherit::synthesize_inits` runs on the AST after `inherit::check` and before overload
renaming and indexing. The initializers it adds are ordinary members from then on: the index
knows them, overloads by type get their names (#326), and `lower/hier.rs` lowers them like
written ones. Plain classes are never touched, so the lowering-identity check still holds. The
pass works root first:
- **Default `init()`.** A root class with subclasses, no `init`, and every stored property
  initialized (or an optional `var`) gets `init() {}`. This is the init the lowering of a plain
  class synthesizes.
- **Implicit `super.init()`.** It is appended to a subclass's designated init that calls neither
  `super.init` nor `self.init`, when the superclass has a designated `init()` that cannot fail,
  throw or suspend. Otherwise the init gets Swift's "'super.init' isn't called on all paths
  before returning from initializer".
- **Rule 1.** A subclass that declares no designated init, and whose new stored properties all
  have initial values, gets a forwarder `init(x: T) { super.init(x: x) }` (`try`/`await` as
  needed, failable as the original) for each designated init of the superclass, declared or
  inherited. A forwarder keeps `required`. Parameter defaults stay on the forwarder's
  parameters, so `Sub()` works for `init(x: Int = 0)`. Variadic and generic inits are not
  forwarded.
- **Rule 2.** A subclass that has every designated init of its superclass (same labels and
  parameter types), declared or inherited, gets a copy of each convenience init of the
  superclass (also those in extensions) that it does not declare itself. The copy's
  `self.init(…)` names the subclass's own init, which gives the copy the subclass's dynamic
  `Self`, as Swift does.
- **`required`.** Each `required init` of the superclass must be among the subclass's inits
  after rules 1 and 2. If it is missing: "'required' initializer 'init(x:)' must be provided by
  subclass of 'B'". If the subclass declares it without `required`: "'required' modifier must
  be present on all overrides of a required initializer".

**`override init` checks** (step 1) now also see a superclass's implicit `init()`, and the
inits a superclass inherits under rule 1. `required` implies `override`, as in Swift.

**A subclass with no initializers** (a new stored property without an initial value, and no
`init`) gets Swift's "class 'Dog' has no initializers", with the note "stored property 'x'
without initial value prevents synthesized initializers".

**Not done.** Constructing through a `required init` needs metatypes, which RustySwift does not
have. So `required` has no runtime role, as the proposal says.

**Tests.** `tests/run/inheritance_init_rules` and `inheritance_init_overloads` (expected output
written by hand, #5), `tests/fail/inherit_required` and `class_inheritance`.

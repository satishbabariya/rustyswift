# Property wrappers on locals, globals and static properties

**Problem.** `wrappers.rs` turned a wrapped instance property into storage `_x` and a computed
property `x` over `_x.wrappedValue`. A local, a global or a static has no computed property to
become: RustySwift has no local or top-level computed variables, and a static computed property
could not be assigned when this was decided (`T.s = 1`, `T.s += 1`; it can now).

**Decision.** The declaration declares only the storage, and the uses are rewritten before the
lowering, still in `wrappers.rs`:

- `@Clamped(0...10) var level = 5` (a local or a global) becomes
  `var _level = Clamped(wrappedValue: 5, 0...10)`; `@Clamped(0...10) static var level = 5`
  becomes `static var _level: Clamped = …`, initialized on first use like every static.
- A use of `level` becomes `_level.wrappedValue` (one `.wrappedValue` per wrapper of a composed
  `@A @B var`), `$level` becomes `_level.projectedValue`, and `T.level`, `Self.level`, `Sub.level`
  (a subclass) and a bare `level` inside the type become `T._level.wrappedValue`. Assignment,
  compound assignment, mutating calls and `&level` then use the existing write-back of a computed
  member (the wrapper's `wrappedValue` setter). A closure that uses `level` captures `_level`.
- The rewrite follows Swift's scopes. A `let`/`var`, parameter, `if let`/`guard let`, `for`,
  `case` or `catch` binding of the same name hides the wrapped variable from where it is bound;
  a type's member of that name hides a global inside the type. `if let level` of a wrapped
  optional gets its value written out (`if let level = _level.wrappedValue`).
- A local without a value whose wrapper has no initializer without one (`@Box var total: Int`)
  declares uninitialized storage; the assignments `total = v` before any other use (also in the
  branches of an `if`) become `_total = Box(wrappedValue: v)`, so Rust's definite-initialization
  check stands in for Swift's.
- A library's wrapped global is written into its interface as its storage
  (`public var _dial: Clamped`); a client recognizes such a global by its name and wrapper type
  and rewrites its uses the same way. A wrapped static is written as declared, so the client's
  own desugaring of the interface finds the same storage.
- Wrong attribute arguments are checked against the wrapper's initializers' labels before the
  lowering, so the errors are Swift's ("missing argument for parameter #2 in call", "extra
  argument in call", "incorrect argument label in call (have …, expected …)").
- Spans: the storage's name in a rewritten use carries the span of the name written and the
  `.wrappedValue` members empty spans, so `--ide-facts` maps the use to the variable's
  declaration; `ide.rs` gives the name the type of the outer `.wrappedValue` (the wrapped value's
  type) for hover. `lower/globals.rs` looks for a global's uses in a declaration's source text
  also under the name without its `_` (the source says `level` where the lowering sees `_level`).

**Deviations from Swift.**

- Swift 6.4 rejects wrappers on global variables ("property wrappers are not yet supported in
  top-level code"); RustySwift accepts them, with the rules of globals. A trap names the storage
  (`global variable '_level' used before its declaration ran`).
- Not supported yet: `willSet`/`didSet` on a wrapped variable, a capture list naming a wrapped
  local (`{ [count] in … }`, an error), and wrappers with more than one generic parameter.

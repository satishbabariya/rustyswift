# Class references in structs and closures; `Set.insert` (#111, #112, #118)

- **Structs holding class references.** Every class gets `impl Debug for C`, which writes what
  `print` shows (`Class::ts_description`: `main.C` or the class's `description`). A struct or enum
  with a class-typed field (`let counter: Counter`, `[String: Item]`) then derives `Debug` like any
  other value type. `describe.rs` counts class references as printable, so such a struct gets its
  `SwiftDescription` impl and prints as Swift does: `Holder(name: "h", counter: main.Counter)`.
- **Closure parameters over class elements.** The closure argument of a standard-library method on
  an Array whose element type is a class (`books.map { $0.title }`, `filter`, `contains`, `first`,
  `forEach`, `sorted(by:)`, `min`/`max(by:)`, `reduce`'s element) has its parameters typed as the
  element (`Lcx::closure_param_hint`), so `$0.title` is the class property read
  `__dollar0.title.get("Book.title")` instead of a move out of the storage. Only class elements get
  the hint: for value elements the runtime passes `&T` to some closures, and typing the parameter as
  `T` would change how its operands are lowered.
- **`first(where:)`, `last(where:)`, `min(by:)`, `max(by:)`** on an Array are typed `Element?`.
- **Empty collections with written types** (`Set<Int>()`, `[String: Int]()`, `Array<Int>()`) have a
  known type, so `seen.insert(x)` on `var seen = Set<Int>()` is the runtime's `ts_insert`, which
  returns Swift's `(inserted: Bool, memberAfterInsert: Element)`.

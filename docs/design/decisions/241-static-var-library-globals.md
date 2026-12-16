# `static var` and a library's public globals (#241)

**Decision.** Both reuse the global cells of #220.

- **`static var`.** A `static var` of a non-generic struct, class or enum, declared in the type
  or in an extension, is a lazy `Global<T>` field named `Type__static__name` in the crate's cells
  struct. Its initializer becomes `__gi_Type__static__name`, lowered with `Self` = the type.
  Initialization is lazy, as Swift's statics are.
  - `Type.name`, `Self.name` and an implicit `name` inside the type's members are rewritten to the
    cell's marker member (`as_member`, `member`), so reads, `modify`, `inout` and mutating calls
    work as for globals.
  - Trap labels read `Type.name`.
  - A generic type's `static var` is rejected with Swift's message.
  - Computed `static var`s (`static var x: Int { … }`) are unchanged.
- **Library globals.** The cells static is now named per crate, `__tsG_<crate>`.
  - In a library, every `public` top-level `var` or `let` is a lazy cell, even one its own
    functions don't use, and even a constant that #68 would hoist. That way the client doesn't
    have to repeat the purity decision.
  - Such a cell is a `pub` field of a `pub` static, re-exported from the crate root.
  - The interface lists each one as `public var name: Type`, with the type the library inferred
    (`type_source`). The initializer is not exported: it runs in the library, on first use.
  - The client registers the interface's public globals, and the `public static var`s of public
    types, as cells whose base is `__tsG_<lib>`, reached through the existing `use ::Lib::*`. Rust
    allows a `#[thread_local]` static to be used from another crate, and the using crate needs no
    feature gate.
  - Exclusivity and the main-thread rule hold across crates: there is one `tswift_rt`, and one
    main thread.

**Alternatives rejected.**
- *Accessor functions* (`pub fn __tsx_name() -> &'static Global<T>`). They cannot return a
  reference to a thread-local, and a closure-taking accessor would change every lowering path.
- *Exporting a library's pure `let`s as `__g_x()` functions.* The client would need to make the
  same purity decision from the interface alone.

**Deviations.**
- In a library, a `public let` built from literals is a cell rather than a constant, so each
  access is checked like a variable's.
- A `public static var` of a library type that clients use needs a type the client can infer
  from its initializer as written in the interface: a literal, a type's initializer, or an
  annotation. Otherwise the client cannot use it: an error at import time would also stop
  clients that never use it.
- The `static var`s of generic types are rejected, as in Swift.

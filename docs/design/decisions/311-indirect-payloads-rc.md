# `indirect` payloads are shared `Rc`s (#311)

**Before.** Every payload of an `indirect` case was a `Box<T>`. A pattern binding is a copy, so
binding a boxed payload through a reference (`switch self`, a `borrowing` parameter) cloned it.
With `Box` that clone is deep: walking a tree copied each subtree at every level, which is
quadratic. Scalar payloads (`Int`, `Character`) also cost an allocation each.

**Now.**

- **Only payloads that could contain the enum are boxed.** Scalars, `String`, `Character` and
  collections (already on the heap) are stored inline (`index::needs_box`). `CaseInfo.boxed` records
  the choice per payload; construction, patterns, printing and the type all follow it.
- **The pointer is `Rc<T>`.** Copying an enum value copies pointers, and copying a payload out of
  an `Rc` is shallow, because its own payloads are `Rc`s too. Enum values are immutable, so the
  sharing cannot be observed. An enum with an `any P` payload is not `Clone`, so it keeps `Box`
  (`CaseInfo.rc`).
- **Bindings are still copies.** `Unref<Rc<T>>` moves the payload out when the `Rc` is not shared,
  else clones it. `Unref<&Rc<T>>` clones.

**Patterns.** A name cannot be moved out of an `Rc` the way it can out of a `Box`. When a
by-value match binds a name beneath an `Rc` deref pattern (`if case .neg(.neg(let x)) = e`,
`for case`), the subject is matched through a reference instead (`match_subject_for`,
`binds_inside_rc`). That match's bindings are then made owned again with `Owned::new(x).ts_owned()`,
which clones a `&T` and passes anything else through. Their pattern bindings drop `mut`; the
rebinding (`let mut x = …`) supplies it. An unboxed payload of an `indirect` case is bound the same
way, so it stays a copy (as the clone out of a `Box` made it) when matched through a reference.

**Cost.** One reference count per shared payload. The parser benchmark went from 9.2x to 3.2x the
Rust baseline.

**Caveat.** `@derive(Serialize)` on an `indirect` enum now needs serde's `rc` feature for its
`Rc` payloads.

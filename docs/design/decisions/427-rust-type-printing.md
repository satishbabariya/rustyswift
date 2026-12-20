# #427: printing Rust types

**Decision.** A Rust type has no Swift `description`. The closest Rust trait stands in for it, the
way Swift prefers `CustomStringConvertible` to reflection:

- `print`, interpolation and `String(describing:)`: `SwiftDescription` (Swift types, unchanged),
  then `Display`, then `Debug`.
- `debugPrint`, and an element, payload or stored property: `debugDescription`, then `Debug`, then
  `Display`. `Debug` is Rust's `CustomDebugStringConvertible`. Before, `debugPrint` preferred
  `Display`, so `debugPrint(t)` with `T: CustomStringConvertible & CustomDebugStringConvertible`
  printed `description`; it now prints `debugDescription`, as Swift does.

**How.** The dispatch is in `rustyswift_rt::describe`; the lowered print calls are unchanged
(`(&Describe(&x)).ts_describe()`).

- **Std value types** get `SwiftDescription` impls: `description` is `Display` (IP and socket
  addresses), the lossy text (`PathBuf`, `Path`, `OsString`, `OsStr`, `CString`, `CStr`), or
  `Debug` when that is all there is (`Duration`, `Instant`, `SystemTime`, `ThreadId`,
  `cmp::Ordering`); `debugDescription` is `Debug` (a path is quoted, like a `String` in an array).
  `BTreeMap` prints like a Dictionary and `BTreeSet`, `VecDeque` and `LinkedList` like an Array.
  `Never` has one too, so `Result<T, Never>` prints `success(…)`. Because these are
  `SwiftDescription`, they print Swift-style inside `[T]`, `T?`, `Result` and tuples.
- **Structs and enums of the program** with a stored property or payload of one of these types
  (`std.path.PathBuf`, or `PathBuf` after `import std.path`) stay printable by reflection
  (`lower/describe.rs`, `STD_DESCRIBED`): `Server(root: "/tmp", timeout: 1.5s)`, not Rust's
  `Server { root: … }`. This changes the lowered code only for such programs.
- **Crate types**, which the runtime cannot implement a trait for, go through autoref dispatch:
  `Describe` gains a third level between `Display` and `Debug`, a `RustContainer` (`Optional`,
  `Result`, `HashMap`, `HashSet`, `BTreeMap`, `BTreeSet` of `Debug` values), reached at the
  mutable autoref step of the temporary receiver. It prints the container in Swift's format with
  each value's `Debug` form: `Optional(Null)`, `failure(Error(…))`, `["k": Number(1)]`. An array
  of crate values needs no level of its own: Rust's `Debug` of a `Vec` is Swift's format.
  `DebugDescribe` is reordered the same way (`SwiftDescription`, `RustContainer`, `Debug`,
  `Display`).

**Limits.** No specialization in the dispatch: a container nested in another container
(`[Value?]`) or a crate value next to a Swift value in a container falls back to `Debug` as a
whole (`[Some(Null)]`), and a program struct with a stored property of a crate type prints with
Rust's derived `Debug`. `String(x)` (unlabeled) keeps its previous levels.

**Deviation from Swift.** None for Swift programs; Swift has no Rust types.

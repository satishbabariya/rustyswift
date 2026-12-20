# Proposal: Rust std is the standard library

**Status:** direction decided by the project owner in
[#427](https://github.com/satishbabariya/rustyswift/issues/427). This document settles the details:
the `import std.<path>` syntax, how names resolve, the migration off the Foundation-style layer,
and how `throws` meets std's `Result`s.

## 0. Summary

| Question | Answer |
|---|---|
| What is the library? | Rust std, with Rust names and Rust semantics. No Swift- or Foundation-style redesigns. |
| What keeps Swift names? | The core vocabulary only (section 2): `Int`…, `Bool`, `String`, `Character`, `Array`, `Dictionary`, `Set`, `Optional`, `Result`, ranges, their Swift members, and a few free functions. These lower straight to `i64`, `String`, `Vec`, `HashMap`, `HashSet`, `Option`, `Result`, with no wrappers. |
| How do I name std items? | By path today (`std.fs.read_to_string(p)`, `std.collections.BTreeMap<K, V>`). New: `import std.collections` brings a module's items into the file's scope; `import std.collections.BTreeMap` brings one item. |
| Collisions? | The program's own declarations win, then Swift core, then imported std items. A std item that a core name hides is reached by its full path (`std.cmp.max`, `std.io.Error`). |
| Foundation-style layer? | Deprecated now (a warning at each use naming the replacement), deleted once nothing in the repository uses it. No new Foundation APIs. |
| `throws` and std? | `try std.fs.read_to_string(path)` already works in an untyped `throws` function, at top level, and with `try?`, `try!` and `do`/`catch`. Gaps are listed in section 4. |

## 1. `import std.<path>`

```swift,ignore
import std.collections            // every public item of std::collections
import std.collections.BTreeMap   // one item
import std.io.Read                // a trait: its methods become callable
```

**Syntax.** `import` followed by a dotted path whose first segment is `std` or `core`. `alloc`
would need an `extern crate`, and std re-exports all of it, so `import alloc.<path>` is an error
that says to import `std.<path>`.

**Meaning.** One `use` item in the file's Rust module (RustySwift imports are file-scoped, as in
Swift):

| RustySwift | Rust |
|---|---|
| `import std.collections` | `use ::std::collections::*;` |
| `import std.sync.mpsc` | `use ::std::sync::mpsc::*;` |
| `import std.collections.BTreeMap` | `use ::std::collections::BTreeMap;` |
| `import std.mem.take` | `use ::std::mem::take;` |

The lowering runs before name resolution, so it cannot ask rustc whether a path names a module.
The rule is syntactic and closed:

- `std.<one segment>` is always a module: a glob.
- A longer path is a module when it is in a fixed table of std's public modules (`std.collections.hash_map`,
  `std.sync.mpsc`, `std.sync.atomic`, `std.os.unix.fs`, …), written down once and checked by a
  test that compiles `use ::std::<path>::*;` for every entry, so a toolchain bump that removes one
  fails the gate. Otherwise it is one item.

Every `use` gets `#[allow(unused_imports)]`, as crate imports do today, because a trait imported
only for its methods looks unused to rustc.

An `import` of `std` or `core` alone is an error: "import a module of std, such as
`import std.collections`". Today such imports are silently ignored, like `import Foundation`;
that keeps working for every other unknown module.

## 2. Name resolution: the program, then Swift core, then std

**Core names**, exactly:

- **Types**: `Int`, `Int8`…`Int64`, `UInt`, `UInt8`…`UInt64`, `Double`, `Float`, `Float32`,
  `Float64`, `Bool`, `String`, `Substring`, `Character`, `Unicode.Scalar`, `Array`,
  `ContiguousArray`, `ArraySlice`, `Dictionary`, `Set`, `Optional`, `Result`, `Range`,
  `ClosedRange`, `Never`, `Void`, `ObjectIdentifier`, `Hasher`, `IndexingIterator`, `AnyIterator`,
  `AnySequence` (the table `builtin_type` in `lower/ty.rs`).
- **Protocols**: `Equatable`, `Hashable`, `Comparable`, `Error`, `CustomStringConvertible`,
  `CustomDebugStringConvertible`, `Copyable`, `Sendable`, `Sequence`, `IteratorProtocol`,
  `Collection` and the rest of `builtin_protocol` in `lower/ty.rs`.
- **Free functions**: `print`, `debugPrint`, `max`, `min`, `abs`, `swap`, `zip`, `stride`,
  `assert`, `precondition`, `fatalError`, `readLine`, `sqrt`, `pow`, `floor`, `ceil`,
  `repeatElement`, `sequence` (the runtime prelude's functions).
- **Members** of the core types that the runtime gives Swift names (`count`, `isEmpty`, `append`,
  `insert`, `remove`, `map`, `filter`, `reduce`, `contains`, `first`, `last`, `sorted`, `split`,
  `joined`, …). Any other member is the Rust one (`len()`, `trim()`, `iter()`, `find(_:)`).

**Order.** A name resolves to, in order:

1. a declaration of the program (or of an imported RustySwift module);
2. a core name;
3. an item brought in by `import std.…`;
4. otherwise, Rust's own prelude.

This is what happens today for members ("when a Swift name and a Rust name collide, the Swift
meaning wins", [rust-interop.md](../../book/reference/rust-interop.md)); this proposal extends it to
imported names. It falls out of Rust's rules with two small pieces of lowering:

- Core types and protocols already lower to absolute paths (`::std::result::Result`,
  `::std::string::String`), so `import std.io` cannot change what `Result` or `Error` means.
  `std.io.Result<T>` and `std.io.Error` stay reachable by path.
- Core free functions come from the runtime's prelude glob. Two globs that export the same name
  (`import std.cmp` and the prelude both have `max`) are ambiguous in Rust. A file with a std
  glob import therefore also gets an explicit `use ::rustyswift_rt::prelude::{max, min, …};` for
  the core functions the program does not declare itself. Explicit imports beat globs, so `max`
  stays Swift's; `std.cmp.max` is Rust's. (`print` and `debugPrint` are lowered by the compiler,
  and `stride`, `repeatElement` and `sequence` have label-mangled runtime names, so no std glob
  can hide them.)
- The program's declarations are Rust items, which shadow glob imports.

An explicit item import of a core name (`import std.mem.swap`) is an error: "`swap` is a Swift
core name; call it as `std.mem.swap`".

## 3. Migration from the Foundation-style layer

Every Foundation-style API that RustySwift supports
(the former `foundation.md`; the table now lives in
[Coming from Foundation](../../book/reference/strings.md#coming-from-foundation)) and its replacement. Where Swift's own
standard library has the operation under a core name, that is listed first; the Rust std spelling
follows. Every example was compiled and run with `rustyswiftc` at the commit of this proposal.

| Foundation-style | Replacement | Notes |
|---|---|---|
| `s.trimmingCharacters(in: .whitespacesAndNewlines)` | `s.trim()` | Rust's `White_Space` includes newlines |
| `s.trimmingCharacters(in: .whitespaces)` | `s.trim_matches(spaces.as_slice())` with `let spaces: [Unicode.Scalar] = [" ", "\t"]` | any `[Unicode.Scalar]` list, or a `Unicode.Scalar` test |
| `s.trimmingCharacters(in: set)` | `s.trim_matches(std.primitive.char.is_alphanumeric)` | `trim_start_matches`, `trim_end_matches` for one side |
| `s.components(separatedBy: ",")` | `s.split(separator: ",", omittingEmptySubsequences: false)`; Rust: `s.split(borrow ",").map { String($0) }` | Rust's `split` matches any `&str`, so it also takes multi-character separators |
| `s.components(separatedBy: .decimalDigits)` | `s.split(std.primitive.char.is_numeric).map { String($0) }` | |
| `s.components(separatedBy: CharacterSet(charactersIn: ",;"))` | `s.split(seps.as_slice()).map { String($0) }` with `let seps: [Unicode.Scalar] = [",", ";"]` | |
| `CharacterSet.whitespaces`, `.newlines`, `.whitespacesAndNewlines` | `std.primitive.char.is_whitespace`, or a `[Unicode.Scalar]` list | |
| `.decimalDigits`, `.letters`, `.alphanumerics` | `std.primitive.char.is_numeric`, `is_alphabetic`, `is_alphanumeric` | |
| `.uppercaseLetters`, `.lowercaseLetters`, `.controlCharacters` | `std.primitive.char.is_uppercase`, `is_lowercase`, `is_control` | |
| `.punctuationCharacters`, `.symbols` | `c.is_ascii_punctuation()` | Rust std has no Unicode punctuation or symbol category; a crate (`unicode-properties`) does |
| `CharacterSet(charactersIn: "abc")` | `let cs: [Unicode.Scalar] = ["a", "b", "c"]`, then `cs.as_slice()` as a pattern | |
| `set.contains(scalar)`, `.union`, `.inverted` | a function `(Unicode.Scalar) -> Bool` combining the tests with `||` and `!` | |
| `s.capitalized` | `s.split(separator: " ").map { $0.prefix(1).uppercased() + $0.dropFirst().lowercased() }.joined(separator: " ")` | no std equivalent; Rust's `to_uppercase()`, `to_lowercase()` work per word |
| `s.padding(toLength: n, withPad: " ", startingAt: 0)` | `String((s + String(repeating: " ", count: n)).prefix(n))` | Rust's `format!("{:<n$}")` needs macros (section 4) |
| `s.range(of: "ll")` | `s.firstRange(of: "ll")`; Rust: `s.find(borrow "ll")` | `find` returns a byte offset, not a `String.Index` |
| `s.replacingOccurrences(of: "a", with: "b")` | `s.replacing("a", with: "b")`; Rust: `s.replace(borrow "a", borrow "b")` | |
| `String(format: "%.2f", x)` | `"\(x, format: ".2")"`, `String(x, format: ".2")` | Rust's format spec, lowered to `format!` |
| `s.contains`, `hasPrefix`, `hasSuffix`, `lowercased`, `uppercased` | unchanged | core Swift, not Foundation |

The examples, as one program:

```swift
let raw = "  Hello, World! \n"
print("[" + raw.trim() + "]")
let spaces: [Unicode.Scalar] = [" ", "\t"]
print("[" + " a\t".trim_matches(spaces.as_slice()) + "]")
let csv = "a,b,,c"
print(csv.split(separator: ",", omittingEmptySubsequences: false))
print(csv.split(borrow ",").map { String($0) })
let digits = "a1b22c"
print(digits.split(std.primitive.char.is_numeric).map { String($0) })
let seps: [Unicode.Scalar] = [",", ";"]
let semi = "a,b;c"
print(semi.split(seps.as_slice()).map { String($0) })
let words = "hello wORLD"
print(words.split(separator: " ").map { $0.prefix(1).uppercased() + $0.dropFirst().lowercased() }.joined(separator: " "))
let ab = "ab"
print(String((ab + String(repeating: ".", count: 5)).prefix(5)) + "|")
let s = "hello"
if let r = s.firstRange(of: "ll") {
    print(s[r])
}
print(s.find(borrow "ll"), s.find(borrow "zz") == nil)
print(s.replacing("l", with: "L"), s.replace(borrow "l", borrow "L"))
let c: Unicode.Scalar = "7"
print(c.is_numeric(), c.is_alphabetic(), c.is_ascii_punctuation())
print("x1".chars().all(std.primitive.char.is_alphanumeric))
```

```output
[Hello, World!]
[a]
["a", "b", "", "c"]
["a", "b", "", "c"]
["a", "b", "", "c"]
["a", "b", "c"]
Hello World
ab...|
ll
Optional(2) true
heLLo heLLo
true false false
true
```

**Behavior differences.** Foundation-style offsets and lengths counted `Character`s; Rust's `find`
and `len` count bytes, and its patterns match `Unicode.Scalar`s, not grapheme clusters. Where that
matters, the core Swift spelling (`firstRange(of:)`, `split(separator:)`, `count`) keeps
`Character` semantics.

## 4. `throws`, `try` and std's `Result`

An untyped `throws` function returns `Result<T, Box<dyn Error>>`, and `try` is Rust's `?`. Every
std error implements `std::error::Error`, so `?` converts it. That makes std functions usable
with `try` today, with no extra lowering:

```swift
func load(_ path: String) throws -> String {
    try std.fs.read_to_string(path)
}
do {
    _ = try load("/no/such/file")
} catch let e as std.io.Error {
    print("io:", e.kind())
} catch {
    print("other:", error)
}
print((try? load("/no/such/file")) == nil)
let n: Int = try "42".parse()
print(n)
func readName(_ path: String) -> std.io.Result<String> {
    std.fs.read_to_string(path)
}
switch readName("/no/such/file") {
case .success(let s): print(s)
case .failure(let e): print("failed:", e.kind())
}
```

```output
io: entity not found
true
42
failed: entity not found
```

**Works today:** `try` on a std call in an untyped `throws` function and at top level; `try?`,
`try!`; `do`/`catch` with `catch let e as std.io.Error`; `throws(std.io.Error)` (typed throws with
the std error type itself); `switch` over a returned `std.io.Result`; `try s.parse()` with the
result type annotated; a function that does not handle the error gets RustySwift's "errors thrown
here are not handled".

**Missing**, in order of how often it is hit:

1. **Typed throws of the program's own error.** Done: `try` converts with an unlabeled
   `init(_ e: std.io.Error)` of `AppError`
   ([decision note](../decisions/427-throws-from-init.md)).
2. **`error as? T` in a bare `catch`.** Done: on an `any Error`, `as?`, `is` and `as!` work for
   any concrete error type, Rust's included ([decision note](../decisions/427-error-value-casts.md)).
3. **Borrows for `&str`, `&Path`, `&[u8]` parameters.** Done. std functions taking `AsRef<Path>` or
   `AsRef<str>` accepted a `String` by value (moving it); those taking `&str` needed `borrow s`
   unless the argument was a literal. A literal passed to a `str` method that takes a pattern
   (`s.split(",")`) is a `&str` ([decision note](../decisions/427-str-pattern-literals.md)). Done
   for `String` values too: a `String` passed to a `str` pattern method, or to any Rust method or
   function (by name or by path, `std.path.Path.new(dir)`) that rustc finds takes a `&str`,
   `&String`, a pattern or a `&S` with `S: AsRef<…>`, is lent
   ([decision note](../decisions/427-string-as-str.md)); a lent temporary kept in a `let`
   (`let parts = s.split("\(sep)")`) lives as long as the binding. Done for other values too: a
   `PathBuf`, a `[UInt8]`, a Swift Array where a `&[T]` is taken, a struct for
   `serde_json.to_string(point)` or a number for `map.get(1)` is lent when rustc finds the callee
   takes a reference ([decision note](../decisions/427-lent-values.md)); a `&mut T` parameter
   takes a Swift `inout` argument, `&buf`.
4. **Rust closures as patterns.** `s.trim_matches { $0 == "," }` does not type as a Rust
   `FnMut(char) -> bool` on its own: its parameter is a Swift `Character`. Done: a closure over one
   `Character` passed to a `str` pattern method (`s.find { $0.isNumber }`,
   `s.trim_matches { $0 == "," }`) is adapted to one, each Unicode scalar becoming the `Character`
   it sees ([decision note](../decisions/427-str-closure-patterns.md)); `s.split { … }` with only a
   closure stays Swift's `split(whereSeparator:)`.
5. **Printing.** Done. A Rust type has no Swift description, so the closest Rust trait stands in,
   the way Swift prefers `CustomStringConvertible` to reflection: `print`, interpolation and
   `String(describing:)` use `Display` when the type has one, else `Debug`; `debugPrint`, and an
   element, payload or stored property, use `Debug` (Rust's `debugDescription`). Swift types
   print as before. Std's common value types (paths and OS strings print their text, `Duration`,
   `Instant`, the `std.net` addresses, `Ordering`, the error types) have `SwiftDescription` impls
   in `rustyswift_rt::describe`, so they print Swift-style inside Swift containers and the
   program's structs too, and `BTreeMap`, `BTreeSet`, `VecDeque` and `LinkedList` print like
   Swift's collections. An `Optional`, `Result`, dictionary or set of a crate's values prints in
   Swift's format with each value's `Debug` form (`Optional(Null)`); deeper nesting falls back to
   `Debug` as a whole, because choosing per element needs specialization. The dispatch is autoref
   dispatch in the runtime; the lowered print calls are unchanged
   ([decision note](../decisions/427-rust-type-printing.md)).
6. **Formatting.** Done: `"\(x, format: ".2")"` and `String(x, format: ".2")` take Rust's format
   spec and lower to `format!` ([decision note](../decisions/427-format-spec.md)). Done for every
   Rust expression and statement macro: `#name(args)` and `#path.name(args)`, Swift's
   freestanding-macro syntax, call one (`#vec(1, 2)`, `#writeln(&out, "{}", x)`,
   `#assert_eq(a, b)`, `#matches(x, case .some(1))`, `#env("HOME")`, `#serde_json.json(p)`), with
   each argument a Swift expression lowered to the tokens of its Rust expression
   ([decision note](../decisions/427-rust-macros.md)).

## 5. Implementation plan

Each step is one PR and keeps the gate green.

1. **This proposal.**
2. **Deprecation warnings** (#429). `#[deprecated(note = "…")]` on the runtime's Foundation-style items,
   so rustc's `deprecated` lint warns at every use, with the span of the call and the
   replacement in the message; `@allow(deprecated)` silences it. Migrate the repository's tests,
   apps, examples and book off the APIs; keep the tests of the deprecated APIs.
3. **`import std.<path>`** (#430; section 1) and the core-name pinning (section 2), with tests in
   `tests/run` and a book section in `rust-interop.md`.
4. **Book.** A chapter "The standard library is Rust's std" (what is core, how to import std,
   common std recipes: files, env, processes, time, threads, collections). `foundation.md` becomes
   the migration table of section 3.
5. **Errors from std calls in Swift words**: gap 1 of section 4 (the `From` error), and `borrow`
   help for gap 3.
6. **Rust macros** (done). `"\(x, format: ".2")"` lowers to `format!`, which unblocked removing
   `String(format:)`; `#name(args)` calls any expression or statement macro
   ([decision note](../decisions/427-rust-macros.md)).
7. **Removal** (done). Delete `rustyswift_rt::foundation`, `lower/foundation.rs`, the `CharacterSet`
   typing in `lower/tyenv.rs`, and `foundation.md`, once no test, app, example or doc uses them.

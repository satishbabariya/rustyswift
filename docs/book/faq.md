# Frequently asked questions

### Is RustySwift Swift?

No. It has Swift's syntax and Rust's semantics. Programs that only use value types and do not rely
on implicit copies often compile unchanged, but RustySwift does not aim to compile existing Swift code.
See [Differences from Swift](differences-from-swift.md).

### Is it a transpiler to Rust?

No. `rustyswiftc` is a rustc driver. It parses `.swift` source and builds rustc's AST in memory, with
spans that point into your file. No Rust source is generated. Type checking, borrow checking and
code generation are rustc's, and errors point at your `.swift` code.

### Does `let b = a` copy the array?

Only if `a` is used again. RustySwift has no reference counting and no copy-on-write, so a value has
one owner: `let b = a` moves `a` at its last use, and copies it (a deep clone) otherwise. Turn on
the `implicit-copy` lint (`-W implicit-copy`) to see every copy the compiler inserts, with a fix
for each. `--no-implicit-copies` turns the copies off: a use after a move is then an error, and
`copy a` is written by hand. See [Values and ownership](reference/ownership.md).

### Do I have to write `borrowing`?

Rarely. A parameter the function only reads is borrowed, so callers keep their values without a
copy. Write `borrowing` on a `public` function or a protocol requirement, where the convention is
part of the signature and is not inferred.

### Does a `for` loop consume my array?

Only at the array's last use. `for x in xs` borrows `xs` when it is used again and the body does
not change it. See [Collections](reference/collections.md#iterating).

### Why can't I read a variable my closure changes?

A closure that changes a variable it captured is a Rust `FnMut`: it borrows the variable mutably
for as long as the closure is alive. Swift shares the variable through a heap box instead.

### Is it fast?

It compiles to the same LLVM IR as the equivalent Rust program, so its speed is Rust's. The
differences are the ones Swift also pays for: overflow checks on arithmetic (in release builds
too) and bounds checks on indexing.

### Why does integer overflow crash my release build?

Because Swift's does. RustySwift compiles with overflow checks in every build mode. Use the reporting
methods (`addingReportingOverflow`) for wrapping arithmetic.

### Is there a garbage collector or ARC?

No. Memory is freed when its owner goes out of scope (Rust's `Drop`). Class objects are reference
counted with `Rc`, like Swift's ARC but without atomics; see [Classes](reference/classes.md).

### Can I use Rust crates?

Yes. Call the standard library's methods by their Rust names and name Rust types in type
positions; crates from crates.io come from a Cargo package passed with `--deps`, or named in a
package's `rustyswift.toml`. See [Rust interop](reference/rust-interop.md) and
[Modules, access control and packages](reference/modules.md).

### Can I use Foundation, SwiftUI or other Apple frameworks?

No. `import Foundation` is accepted and ignored. The standard library is Rust's `std`; the core
types (`String`, `Array`, `Dictionary`, `Set`, `Optional`) keep Swift's names on top of it. The
runtime still has a few Foundation-style string APIs (`CharacterSet`, `trimmingCharacters(in:)`,
`String(format:)`), but they are deprecated; [Foundation-style string APIs](reference/foundation.md)
lists them and their std replacements.

### Why does `"café" == "cafe\u{301}"` print `true`?

Because Swift compares strings by canonical equivalence, and so does rustyswift: both spellings are the
same text. `count` counts grapheme clusters, and a `Character` is a whole cluster. The exception is
`String` keys of a `Dictionary` or `Set`, which are compared byte for byte; see
[Strings](reference/strings.md).

### Which platforms are supported?

Linux x86_64 is tested. The release workflow also builds macOS arm64, which is untested. RustySwift
needs rustup and a C linker; see the [README](../../README.md#install).

### Why does RustySwift need a nightly Rust?

It links rustc's internal crates (`rustc_driver`, `rustc_ast`), which are only available on
nightly, so each rustyswift version is pinned to one nightly toolchain. `rustyswift setup` installs it.

### Can I see the Rust that RustySwift generates?

There is no generated Rust source, and rustc's pretty-printers do not show the lowered items yet.
`RUSTYSWIFT_RUST_DIAGNOSTICS=1` shows rustc's untranslated error messages, which mention the generated
names. [docs/DESIGN.md](../DESIGN.md) describes the lowering of every construct.

### How do I run tests?

`rustyswift test` compiles and runs every `.swift` file under `./tests`, and compares the output with
a `name.out` file next to it. There are no `@test` functions yet.

### Where do I report a bug or a confusing error?

Open an issue on the repository with the smallest program that shows it. For a diagnostic that
still uses Rust terms, see [issue #73](https://github.com/satishbabariya/rustyswift/issues/73).

### How are the examples in this book checked?

`tests/docs/run.sh` extracts every `swift` code block from `docs/book`, compiles it, runs it, and
compares its output with the `output` block that follows. Blocks marked `swift,fail` must not
compile, `swift,trap` must stop with a trap, and `swift,ignore` (only used for planned features) are
skipped. CI runs it on every pull request.

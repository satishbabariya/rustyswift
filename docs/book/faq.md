# Frequently asked questions

### Is tswift Swift?

No. It has Swift's syntax and Rust's semantics. Programs that only use value types and do not rely
on implicit copies often compile unchanged, but tswift does not aim to compile existing Swift code.
See [Differences from Swift](differences-from-swift.md).

### Is it a transpiler to Rust?

No. `tswiftc` is a rustc driver. It parses `.tswift` source and builds rustc's AST in memory, with
spans that point into your file. No Rust source is generated. Type checking, borrow checking and
code generation are rustc's, and errors point at your `.tswift` code.

### Why does `let b = a` make `a` unusable?

Because the value moved. tswift has no reference counting and no copy-on-write, so a value has one
owner. Write `copy a` for an independent copy, make the receiving parameter `borrowing`, or make
your type `Copyable` if it is small. See [Values and ownership](reference/ownership.md).

### Why do I have to write `borrowing` so often?

Parameters are owned by default, as in Rust. A function that only reads a `String`, an array or a
struct should take it `borrowing`; then callers keep their values. `Int`, `Double`, `Bool` and
other `Copyable` types do not need it.

### Why did my `for` loop eat my array?

`for x in xs` consumes `xs`. Write `for x in borrow xs`.

### Why must my closure be a `var`?

A closure that changes a variable it captured is a Rust `FnMut`, and calling it changes the
closure. Today a returned closure also needs `var` even if it changes nothing
([issue #40](https://github.com/satishbabariya/rustyswift/issues/40)).

### Is it fast?

It compiles to the same LLVM IR as the equivalent Rust program, so its speed is Rust's. The
differences are the ones Swift also pays for: overflow checks on arithmetic (in release builds
too) and bounds checks on indexing.

### Why does integer overflow crash my release build?

Because Swift's does. tswift compiles with overflow checks in every build mode. Use the reporting
methods (`addingReportingOverflow`) for wrapping arithmetic.

### Is there a garbage collector or ARC?

No. Memory is freed when its owner goes out of scope (Rust's `Drop`). Classes, when they arrive,
will be reference counted with `Rc`, like Swift's ARC but without atomics.

### Can I use Rust crates?

The Rust standard library, yes: call Rust methods by their Rust names and name Rust types in type
positions. Third-party crates and Cargo integration are planned
([issue #10](https://github.com/satishbabariya/rustyswift/issues/10)). See
[Rust interop](reference/rust-interop.md).

### Can I use Foundation, SwiftUI or other Apple frameworks?

No. `import Foundation` is accepted and ignored. The standard library is the tswift runtime on top
of Rust's `std`.

### Why does printing my struct show `Point { x: 1, y: 2 }`?

That is Rust's `Debug` format. Swift's format (`Point(x: 1, y: 2)`) is being implemented
([issue #17](https://github.com/satishbabariya/rustyswift/issues/17)). Conform to
`CustomStringConvertible` to choose the output yourself.

### Why does `"café" == "cafe\u{301}"` print `false`?

`==` on strings compares bytes today; the canonical comparison is implemented in the runtime and
being wired into the compiler ([issue #15](https://github.com/satishbabariya/rustyswift/issues/15)).
`count`, `hasPrefix`, `contains` and `switch` patterns are already canonical.

### Which platforms are supported?

Linux x86_64 is tested. The release workflow also builds macOS arm64, which is untested. tswift
needs rustup and a C linker; see the [README](../../README.md#install).

### Why does tswift need a nightly Rust?

It links rustc's internal crates (`rustc_driver`, `rustc_ast`), which are only available on
nightly, so each tswift version is pinned to one nightly toolchain. `tswift setup` installs it.

### Can I see the Rust that tswift generates?

There is no generated Rust source, and rustc's pretty-printers do not show the lowered items yet.
`TSWIFT_RUST_DIAGNOSTICS=1` shows rustc's untranslated error messages, which mention the generated
names. [docs/DESIGN.md](../DESIGN.md) describes the lowering of every construct.

### How do I run tests?

`tswift test` compiles and runs every `.tswift` file under `./tests`, and compares the output with
a `name.out` file next to it. There are no `@test` functions yet.

### Where do I report a bug or a confusing error?

Open an issue on the repository with the smallest program that shows it. For a diagnostic that
still uses Rust terms, see [issue #73](https://github.com/satishbabariya/rustyswift/issues/73).

### How are the examples in this book checked?

`tests/docs/run.sh` extracts every `swift` code block from `docs/book`, compiles it, runs it, and
compares its output with the `output` block that follows. Blocks marked `swift,fail` must not
compile, `swift,trap` must stop with a trap, and `swift,ignore` (only used for planned features) are
skipped. CI runs it on every pull request.

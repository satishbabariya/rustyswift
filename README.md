# tswift

**Rust core, Swift syntax.** tswift is a programming language that reads like Swift and behaves
like Rust: values move, borrows are checked, and there is no garbage collector and no ARC.

It is not a transpiler. `tswiftc` is a second frontend *inside* rustc: it parses `.tswift`
source, builds rustc's own AST in memory with spans that point into your `.tswift` file, and
hands it to rustc. Name resolution, type checking, the borrow checker, MIR and LLVM codegen are
all rustc's. No Rust source text is ever generated, and errors point at your code, in Swift
terms:

```text
error[E0382]: borrow of moved value: `a`
 --> mv.tswift:3:7
  |
1 | let a = ["x"]
  |     - move occurs because `a` has type `[String]`, which is not `Copyable`
2 | let b = a
  |         - value moved here
3 | print(a.count)
  |       ^ value borrowed here after move
  |
help: consider passing a copy if the performance cost is acceptable
  |
2 | let b = copy a
  |         ++++
```

> **Status: research prototype.** It compiles real programs (see `examples/` and `tests/run/`),
> but the language is incomplete, it changes without notice, and it depends on a pinned nightly
> Rust. Don't use it for anything that matters yet. See [Project status](#project-status).

## Hello, world

```swift
// hello.tswift
struct Point {
    var x: Int
    var y: Int

    mutating func move(by dx: Int) {
        x += dx
    }
}

func greet(_ name: borrowing String) -> String {
    "Hello, \(name)!"
}

let name = "world"
print(greet(borrow name))

var p = Point(x: 1, y: 2)
p.move(by: 3)
print("p = (\(p.x), \(p.y))")
```

```console
$ tswift run hello.tswift
Hello, world!
p = (4, 2)
```

## Documentation

**[The tswift book](docs/book/README.md)** is the user documentation: a
[tutorial](docs/book/tutorial.md) for Swift and for Rust developers, a
[language reference](docs/book/reference/README.md), the complete list of
[differences from Swift](docs/book/differences-from-swift.md), and an [FAQ](docs/book/faq.md).
Every code sample in it is compiled and run by `tests/docs/run.sh`.

## Install

tswift needs [rustup](https://rustup.rs) and a C toolchain (`cc`, used as the linker). It is
tested on Linux x86_64; the release workflow also builds macOS arm64 bundles, which are untested.
The compiler links one specific nightly's `librustc_driver`, so installing tswift also installs
that nightly through rustup (a few hundred MB, once).

### From a release bundle (`tswift setup`)

This works like Kani's `cargo kani setup`. Get the small `tswift` CLI, then let it install the
compiler and the toolchain:

```sh
cargo install --git https://github.com/satishbabariya/rustyswift tswift
tswift setup                         # downloads the release bundle for this version and target
# or, with a bundle you already have:
tswift setup --bundle tswift-0.1.0-x86_64-unknown-linux-gnu.tar.gz
export PATH="$HOME/.tswift/bin:$PATH"
```

`tswift setup` unpacks the bundle into `~/.tswift/<version>/`, runs
`rustup toolchain install <pinned nightly> --profile minimal`, links
`~/.tswift/<version>/toolchain` to that toolchain, links `~/.tswift/bin/{tswift,tswiftc}`, and
compiles a hello world to check the result. The `tswift` CLI itself builds with stable Rust.

You can also unpack a bundle anywhere and run `<dir>/bin/tswift setup`, which sets up that
directory in place.

### From source (`scripts/install.sh`)

```sh
git clone https://github.com/satishbabariya/rustyswift && cd rustyswift
scripts/install.sh                   # or: scripts/install.sh --prefix /opt/tswift
export PATH="$HOME/.tswift/bin:$PATH"
```

This builds `tswiftc` and `tswift` in release mode with the pinned nightly (including
`rustc-dev`) and installs them. The installed toolchain does not refer back to the checkout, so
you can delete the checkout afterwards. `scripts/package.sh` builds the release tarball for the
current target into `dist/`.

An install looks like this:

```text
~/.tswift/
  bin/tswift  -> ../0.1.0/bin/tswift
  bin/tswiftc -> ../0.1.0/bin/tswiftc
  0.1.0/
    bin/tswift, bin/tswiftc
    lib/tswift/libtswift_rt.rlib     the runtime, built by the same rustc as tswiftc
    TOOLCHAIN                        the pinned nightly, e.g. nightly-2026-12-16
    toolchain -> ~/.rustup/toolchains/nightly-2026-12-16-<target>
```

## The `tswift` command

| command | what it does |
|---|---|
| `tswift run [--release] file.tswift [args...]` | Compile into a cache directory (`~/.cache/tswift`) and run. Arguments after the file go to the program. It recompiles only when the source or the compiler is newer than the cached binary. `tswift file.tswift` does the same. A directory instead of a file is a multi-file module. |
| `tswift build [--release] [-o out] file.tswift... [-- rustc flags...]` | Compile an executable (default name: the file's stem, in the current directory). Several files, or a directory, are compiled together as one module. Debug builds use `-g`, `--release` uses `-O`. Anything after `--` goes to rustc. |
| `tswift test [--release] [file-or-dir...]` | Compile and run every `.tswift` file under the given paths (default `./tests`). A test passes when it exits with status 0 and, if `name.out` exists next to `name.tswift`, its stdout matches that file exactly. There are no `@test` functions yet. |
| `tswift build`, `tswift run [args...]`, `tswift test` in a package | A directory with a `tswift.toml` is a package: its module is `src/`, it can depend on other tswift packages (libraries) and on Cargo crates, and it builds into `.build/`. See [Modules, access control and packages](docs/book/reference/modules.md). |
| `tswift setup [--bundle path-or-url] [--force]` | Install the pinned toolchain and the compiler (see above). |
| `tswift --version` | Print the version, the pinned toolchain and the `tswiftc` in use. |
| `tswift <command> --help` | Print the usage and options of `run`, `build`, `test` or `setup` (`-h` too; `--version` works on every command). For `run`, a flag after the program goes to the program. |

`tswiftc` is the compiler underneath: `tswiftc file.tswift... -o out [rustc flags...]` (with
`--crate-type lib`, a library and its `.tswiftmodule` interface). You can run
it directly, but `tswift` is the supported interface. Environment variables: `TSWIFT_HOME`
(install root, default `~/.tswift`), `TSWIFTC` (use this compiler), `TSWIFT_SYSROOT` (use this
Rust sysroot), `TSWIFT_CACHE_DIR`, and `TSWIFT_RUST_DIAGNOSTICS=1` (show rustc's untranslated
errors).

## Differences from Swift

tswift keeps Swift's syntax but uses Rust's semantics. It does not aim to compile existing Swift
code. The main differences (the full list, with reasons, is in
[Differences from Swift](docs/book/differences-from-swift.md); the design is in [docs/DESIGN.md](docs/DESIGN.md)):

- **Values move.** `let b = a` moves `a` unless its type is `Copyable` (`Int`, `Double`, `Bool`, or
  a type that conforms). Use `copy a` for an explicit clone. There is no copy-on-write.
- **Explicit borrowing.** Parameters are owned by default. `borrowing T` is a shared borrow,
  `inout T` is `&mut T` (call with `&x`), `consuming T` takes ownership. At call sites write
  `borrow x`, `&x` or `consume x`.
- **`for x in xs` consumes `xs`** (Rust's `IntoIterator`). Write `for x in xs.iter()` or
  `for x in borrow xs` to iterate without moving.
- **Classes are `Rc`s, without inheritance.** `struct`, `enum`, `protocol` (a Rust trait) and
  `extension` (an `impl`) are the main building blocks; a `class` is reference counted, with
  `deinit`, `weak`/`unowned` and per-property exclusivity checks, and every class is `final`.
- **Closures follow Rust.** There are no shared capture boxes. A closure that mutates its captures
  must be stored in a `var`, and escaping closures capture by move.
- **Errors are `Result`.** `throws(E)` returns `Result<R, E>`; untyped `throws` uses a boxed error.
- **Overflow traps.** Arithmetic is compiled with overflow checks in every build mode, and numeric
  conversions such as `Int32(x)` trap on loss, as in Swift.
- **Types map directly onto Rust's**: `Int` is `i64`, `[T]` is `Vec<T>`, `[K: V]` is `HashMap`,
  `T?` is `Option<T>`, `String` is Rust's `String`. The runtime gives strings Swift's semantics
  (grapheme-cluster `count`, canonical `==`), but the compiler still lowers `Character` to a
  Rust `char` (one Unicode scalar) in some places.
- **Modules are crates.** Several `.tswift` files compile together into one crate; `public`,
  `internal`, `fileprivate`/`private` are `pub`, `pub(crate)` and file-private; a library is an
  `.rlib` that another module `import`s; a `tswift.toml` package builds a module and its
  dependencies.
- **Not supported yet:** class inheritance, custom operators, macros, key paths and
  `async`/`await`.

## Project status

tswift is an experiment, and an honest outside review ([docs/REVIEW.md](docs/REVIEW.md)) treats it
as a research prototype. What exists today:

- A lexer and parser for a substantial Swift subset, and a lowering to rustc's AST.
- Rustc's type checker, borrow checker and codegen, with diagnostics rewritten into Swift terms.
- A small runtime (`tswift-rt`) that gives Rust's std types Swift method names.
- About 25 end-to-end tests (`./tests/run.sh`): programs with expected output, and programs
  that must fail with specific Swift-worded errors.

Known gaps include member resolution that falls back to names when a type is unknown (generics,
protocol values), `Character` lowering, class inheritance, IDE support, and CI
that runs (the workflows exist). The tswift compiler depends on unstable rustc internals, so each version is tied to one
nightly. The plan to "production ready" is in [docs/ROADMAP.md](docs/ROADMAP.md).

## Repository layout

| path | contents |
|---|---|
| `crates/tswift-syntax` | lexer, parser, AST (no rustc dependency) |
| `crates/tswiftc` | the compiler: rustc driver, declaration index, lowering, diagnostics |
| `crates/tswift-rt` | the runtime library linked into every program |
| `crates/tswift` | the `tswift` CLI (stable Rust, no rustc dependency) |
| `examples/`, `tests/` | example programs and end-to-end tests |
| `scripts/` | `install.sh`, `package.sh` |
| `docs/` | design, review, roadmap, research notes |

Build and test from a checkout with `cargo build` and `./tests/run.sh` (`rustup` picks up the
pinned nightly from `rust-toolchain.toml`).

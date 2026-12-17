# RustySwift

**Rust core, Swift syntax.** RustySwift is a programming language that reads like Swift and behaves
like Rust: values move, borrows are checked, and there is no garbage collector and no ARC.

It is not a transpiler. `rustyswiftc` is a second frontend *inside* rustc: it parses `.swift`
source, builds rustc's own AST in memory with spans that point into your `.swift` file, and
hands it to rustc. Name resolution, type checking, the borrow checker, MIR and LLVM codegen are
all rustc's. No Rust source text is ever generated, and errors point at your code, in Swift
terms:

```text
error[E0382]: borrow of moved value: `a`
 --> mv.swift:3:7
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
// hello.swift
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
$ rustyswift run hello.swift
Hello, world!
p = (4, 2)
```

## Documentation

**[The RustySwift book](docs/book/README.md)** is the user documentation: a
[tutorial](docs/book/tutorial.md) for Swift and for Rust developers, a
[language reference](docs/book/reference/README.md), the complete list of
[differences from Swift](docs/book/differences-from-swift.md), and an [FAQ](docs/book/faq.md).
Every code sample in it is compiled and run by `tests/docs/run.sh`.

## Install

RustySwift needs [rustup](https://rustup.rs) and a C toolchain (`cc`, used as the linker). It is
tested on Linux x86_64; the release workflow also builds macOS arm64 bundles, which are untested.
The compiler links one specific nightly's `librustc_driver`, so installing RustySwift also installs
that nightly through rustup (a few hundred MB, once).

### From a release bundle (`rustyswift setup`)

This works like Kani's `cargo kani setup`. Get the small `rustyswift` CLI, then let it install the
compiler and the toolchain:

```sh
cargo install --git https://github.com/satishbabariya/rustyswift rustyswift
rustyswift setup                         # downloads the release bundle for this version and target
# or, with a bundle you already have:
rustyswift setup --bundle rustyswift-0.1.0-x86_64-unknown-linux-gnu.tar.gz
export PATH="$HOME/.rustyswift/bin:$PATH"
```

`rustyswift setup` unpacks the bundle into `~/.rustyswift/<version>/`, runs
`rustup toolchain install <pinned nightly> --profile minimal`, links
`~/.rustyswift/<version>/toolchain` to that toolchain, links `~/.rustyswift/bin/{rustyswift,rustyswiftc}`, and
compiles a hello world to check the result. The `rustyswift` CLI itself builds with stable Rust.

You can also unpack a bundle anywhere and run `<dir>/bin/rustyswift setup`, which sets up that
directory in place.

### From source (`scripts/install.sh`)

```sh
git clone https://github.com/satishbabariya/rustyswift && cd rustyswift
scripts/install.sh                   # or: scripts/install.sh --prefix /opt/rustyswift
export PATH="$HOME/.rustyswift/bin:$PATH"
```

This builds `rustyswiftc` and `rustyswift` in release mode with the pinned nightly (including
`rustc-dev`) and installs them. The installed toolchain does not refer back to the checkout, so
you can delete the checkout afterwards. `scripts/package.sh` builds the release tarball for the
current target into `dist/`.

An install looks like this:

```text
~/.rustyswift/
  bin/rustyswift  -> ../0.1.0/bin/rustyswift
  bin/rustyswiftc -> ../0.1.0/bin/rustyswiftc
  0.1.0/
    bin/rustyswift, bin/rustyswiftc
    lib/rustyswift/librustyswift_rt.rlib     the runtime, built by the same rustc as rustyswiftc
    TOOLCHAIN                        the pinned nightly, e.g. nightly-2026-12-16
    toolchain -> ~/.rustup/toolchains/nightly-2026-12-16-<target>
```

### Coming from tswift

The project used to be called tswift. Everything now uses the RustySwift name, and source files
end in `.swift`:

- the commands are `rustyswift` and `rustyswiftc`;
- packages use a `rustyswift.toml` manifest;
- the install directory is `~/.rustyswift`;
- the environment variables are `RUSTYSWIFT_*` (for example `RUSTYSWIFT_HOME`);
- library interfaces are `.rustyswiftmodule` files.

The old names are not recognised any more. Rename `*.tswift` files to `*.swift` and `tswift.toml`
to `rustyswift.toml`, then reinstall (see above).

## The `rustyswift` command

| command | what it does |
|---|---|
| `rustyswift run [--release] file.swift [args...]` | Compile into a cache directory (`~/.cache/rustyswift`) and run. Arguments after the file go to the program. It recompiles only when the source or the compiler is newer than the cached binary. `rustyswift file.swift` does the same. A directory instead of a file is a multi-file module. |
| `rustyswift build [--release] [-o out] file.swift... [-- rustc flags...]` | Compile an executable (default name: the file's stem, in the current directory). Several files, or a directory, are compiled together as one module. Debug builds use `-g`, `--release` uses `-O`. Anything after `--` goes to rustc. |
| `rustyswift test [--release] [file-or-dir...]` | Compile and run every `.swift` file under the given paths (default `./tests`). A test passes when it exits with status 0 and, if `name.out` exists next to `name.swift`, its stdout matches that file exactly. There are no `@test` functions yet. |
| `rustyswift build`, `rustyswift run [args...]`, `rustyswift test` in a package | A directory with a `rustyswift.toml` is a package: its module is `src/`, it can depend on other RustySwift packages (libraries) and on Cargo crates, and it builds into `.build/`. See [Modules, access control and packages](docs/book/reference/modules.md). |
| `rustyswift setup [--bundle path-or-url] [--force]` | Install the pinned toolchain and the compiler (see above). |
| `rustyswift --version` | Print the version, the pinned toolchain and the `rustyswiftc` in use. |
| `rustyswift <command> --help` | Print the usage and options of `run`, `build`, `test` or `setup` (`-h` too; `--version` works on every command). For `run`, a flag after the program goes to the program. |

`rustyswiftc` is the compiler underneath: `rustyswiftc file.swift... -o out [rustc flags...]` (with
`--crate-type lib`, a library and its `.rustyswiftmodule` interface). You can run
it directly, but `rustyswift` is the supported interface. Environment variables: `RUSTYSWIFT_HOME`
(install root, default `~/.rustyswift`), `RUSTYSWIFTC` (use this compiler), `RUSTYSWIFT_SYSROOT` (use this
Rust sysroot), `RUSTYSWIFT_CACHE_DIR`, and `RUSTYSWIFT_RUST_DIAGNOSTICS=1` (show rustc's untranslated
errors).

## Differences from Swift

RustySwift keeps Swift's syntax but uses Rust's semantics. It does not aim to compile existing Swift
code. The main differences (the full list, with reasons, is in
[Differences from Swift](docs/book/differences-from-swift.md); the design is in [docs/DESIGN.md](docs/DESIGN.md)):

- **A copy is a clone.** `let b = a` moves `a` at its last use and copies it (a `clone()`) when
  `a` is used again. There is no copy-on-write, so a copy costs O(n); the `implicit-copy` lint
  (`-W implicit-copy`) shows each one, and `--no-implicit-copies` makes every move explicit (a use
  after a move is then an error, and `copy a` is the explicit clone).
- **Inferred borrowing.** A parameter the function only reads is borrowed, one it keeps is owned.
  `borrowing T`, `consuming T` and `inout T` (`&mut T`, call with `&x`) are explicit, and
  `copy x`, `consume x` and `borrow x` keep their meaning.
- **`for x in xs` borrows `xs`** when `xs` is used again, and consumes it otherwise (Rust's
  `IntoIterator`).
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
- **Modules are crates.** Several `.swift` files compile together into one crate; `public`,
  `internal`, `fileprivate`/`private` are `pub`, `pub(crate)` and file-private; a library is an
  `.rlib` that another module `import`s; a `rustyswift.toml` package builds a module and its
  dependencies.
- **Not supported yet:** class inheritance, custom operators, macros, key paths and
  `async`/`await`.

## Project status

RustySwift is an experiment, and an honest outside review ([docs/REVIEW.md](docs/REVIEW.md)) treats it
as a research prototype. What exists today:

- A lexer and parser for a substantial Swift subset, and a lowering to rustc's AST.
- Rustc's type checker, borrow checker and codegen, with diagnostics rewritten into Swift terms.
- A small runtime (`rustyswift-rt`) that gives Rust's std types Swift method names.
- About 25 end-to-end tests (`./tests/run.sh`): programs with expected output, and programs
  that must fail with specific Swift-worded errors.

Known gaps include member resolution that falls back to names when a type is unknown (generics,
protocol values), `Character` lowering, class inheritance, IDE support, and CI
that runs (the workflows exist). The RustySwift compiler depends on unstable rustc internals, so each version is tied to one
nightly. The plan to "production ready" is in [docs/ROADMAP.md](docs/ROADMAP.md).

## Repository layout

| path | contents |
|---|---|
| `crates/rustyswift-syntax` | lexer, parser, AST (no rustc dependency) |
| `crates/rustyswiftc` | the compiler: rustc driver, declaration index, lowering, diagnostics |
| `crates/rustyswift-rt` | the runtime library linked into every program |
| `crates/rustyswift` | the `rustyswift` CLI (stable Rust, no rustc dependency) |
| `examples/`, `tests/` | example programs and end-to-end tests |
| `scripts/` | `install.sh`, `package.sh` |
| `docs/` | design, review, roadmap, research notes |

Build and test from a checkout with `cargo build` and `./tests/run.sh` (`rustup` picks up the
pinned nightly from `rust-toolchain.toml`).

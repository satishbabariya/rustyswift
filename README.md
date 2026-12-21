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

> **Status: pre-1.0.** It compiles real multi-file programs and packages (see `examples/`,
> `tests/run/` and the apps in `tests/apps/`), but the language still changes without notice and
> each version depends on one pinned nightly Rust. See [Project status](#project-status).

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

## A tour of the language

Structs, enums, protocols, classes with single inheritance, typed `throws`, and `async`/`await`
with actors all work, with Rust semantics underneath:

```swift
protocol Shape {
    func area() -> Double
}

struct Circle: Shape {
    var r: Double
    func area() -> Double { 3.14159 * r * r }
}

class Animal {
    let name: String
    init(name: String) { self.name = name }
    func speak() -> String { "..." }
}

final class Dog: Animal {
    override func speak() -> String { "woof" }
}

actor Counter {
    var value = 0
    func increment() -> Int {
        value += 1
        return value
    }
}

enum ParseError: Error { case empty }

func parse(_ s: String) throws(ParseError) -> Int {
    guard !s.isEmpty else { throw .empty }
    return s.count
}

let shapes: [any Shape] = [Circle(r: 1), Circle(r: 2)]
print(shapes.map { $0.area() }.reduce(0.0, +))

let pets: [Animal] = [Animal(name: "cat"), Dog(name: "rex")]
for p in pets { print("\(p.name): \(p.speak())") }

let c = Counter()
_ = await c.increment()
print(await c.increment())

do {
    _ = try parse("")
} catch {
    print("error: \(error)")
}
```

```console
$ rustyswift run tour.swift
15.70795
cat: ...
rex: woof
2
error: empty
```

What the compiler covers today:

- **Values and ownership**: structs, enums with payloads, tuples, generics with `where` clauses,
  `borrowing`/`consuming`/`inout` parameters, `copy`/`consume`/`borrow`, and inferred
  borrowing (see [Differences from Swift](#differences-from-swift)).
- **Protocols**: associated types, protocol extensions, conditional conformances, `some P` and
  `any P`, operator functions, subscripts.
- **Classes**: reference counted (`Rc`), with `deinit`, `weak`/`unowned`, single inheritance,
  `override`, `super`, Swift's initializer rules, and `as?`/`as!`/`is` between classes
  ([Classes](docs/book/reference/classes.md)).
- **Errors**: `throws` and typed `throws(E)`, lowered to Rust's `Result`
  ([Errors](docs/book/reference/errors.md)).
- **Concurrency**: `async`/`await`, `Task`, `async let`, task groups, cancellation, actors,
  `AsyncSequence`, `AsyncStream` and continuations, on a deterministic single-threaded executor
  ([Concurrency](docs/book/reference/concurrency.md)).
- **Modules and packages**: multi-file modules, access control, libraries with
  `.rustyswiftmodule` interfaces, and `rustyswift.toml` packages that depend on other packages
  and on Cargo crates ([Modules, access control and packages](docs/book/reference/modules.md)).
- **Rust interop**: Rust std is the standard library, so Rust types, methods and paths are usable
  directly (`std.collections.BTreeMap`, `s.len()`); crates from crates.io (serde, tokio, …) can
  be imported, and `@derive(…)` and Rust attribute macros apply to RustySwift types
  ([Rust interop](docs/book/reference/rust-interop.md)).
- **Tooling**: the `rustyswift` CLI (`run`, `build`, `test`, `setup`), a language server
  (`rustyswift lsp`), and a VS Code extension ([Editor setup](#editor-support)).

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
    lib/rustyswift/core-<key>/               the standard library's RustySwift part (stdlib/), built by rustyswiftc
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
| `rustyswift run`/`build`/`test` with `--threads N` (or `auto`) | Run tasks on the threaded executor with `N` worker threads instead of the default single-threaded, deterministic one. A package sets it with `[async] threads = N`. See [Concurrency](docs/book/reference/concurrency.md#running-tasks-on-several-threads). |
| `rustyswift run`/`build`/`test` with `--deps <Cargo package>`, `--extern name=path`, `-L dir` | Make Rust crates importable: `--deps` builds a Cargo package's `[dependencies]` with the pinned toolchain; `--extern` and `-L` pass crates you built yourself. See [Rust interop](docs/book/reference/rust-interop.md#using-rust-crates). |
| `rustyswift setup [--bundle path-or-url] [--force]` | Install the pinned toolchain and the compiler (see above). |
| `rustyswift lsp` | Run the language server over stdin and stdout (see [Editor support](#editor-support)). |
| `rustyswift --version` | Print the version, the pinned toolchain and the `rustyswiftc` in use. |
| `rustyswift <command> --help` | Print the usage and options of `run`, `build`, `test`, `setup` or `lsp` (`-h` too; `--version` works on every command). For `run`, a flag after the program goes to the program. |

`rustyswiftc` is the compiler underneath: `rustyswiftc file.swift... -o out [rustc flags...]` (with
`--crate-type lib`, a library and its `.rustyswiftmodule` interface; `--threads N` for the
threaded executor). You can run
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
- **Classes are `Rc`s.** `struct`, `enum`, `protocol` (a Rust trait) and `extension` (an
  `impl`) are the main building blocks; a `class` is reference counted, with `deinit`,
  `weak`/`unowned` and run-time exclusivity checks on its `var` properties. Single inheritance
  works (a class with subclasses is a trait object); a few combinations, such as some standard
  library conformances in a hierarchy, are still errors.
- **Async code is deterministic.** `async`/`await`, tasks, task groups and actors run on a
  single-threaded executor in the runtime, so every run prints the same output. `Sendable` is
  accepted but not checked, and there is no multi-threaded executor yet.
- **Closures follow Rust.** There are no shared capture boxes. A closure that mutates its captures
  must be stored in a `var`, and escaping closures capture by move.
- **Errors are `Result`.** `throws(E)` returns `Result<R, E>`; untyped `throws` uses a boxed error.
- **Overflow traps.** Arithmetic is compiled with overflow checks in every build mode, and numeric
  conversions such as `Int32(x)` trap on loss, as in Swift.
- **Types map directly onto Rust's**: `Int` is `i64`, `UInt` is `usize`, `[T]` is `Vec<T>`,
  `[K: V]` is `HashMap`, `T?` is `Option<T>`, `String` is Rust's `String`. The runtime gives
  strings Swift's semantics (grapheme-cluster `count`, canonical `==`).
- **Rust std instead of Foundation.** There is no Foundation layer; Rust's standard library is
  the standard library, and Swift names are kept for the core collections and strings.
- **Dynamic casts ask the value, or a compiler-built table.** `is`, `as?` and `as!` work on `Any`,
  existentials, generic values, functions, errors and classes. A struct or enum lists the
  protocols it conforms to; the compiler lists the other conformers. A conditional conformance
  is not seen (the compiler warns). There is no `Mirror`.
- **Modules are crates.** Several `.swift` files compile together into one crate; `public`,
  `internal`, `fileprivate`/`private` are `pub`, `pub(crate)` and file-private; a library is an
  `.rlib` that another module `import`s; a `rustyswift.toml` package builds a module and its
  dependencies.
- **Not supported:** custom operators (`infix operator`), Swift macros, key paths, `#if` and
  result builders. The full list, with status, is in
  [Part 2 of Differences from Swift](docs/book/differences-from-swift.md#part-2-not-implemented-yet).

## Editor support

`rustyswift lsp` is a Language Server Protocol server that ships with the CLI. It reports the
compiler's own errors and warnings when a file is opened or saved (the whole module for a file in
a package), and provides the outline, go to definition (also into a library package's sources)
and hover with the types the compiler inferred.

`editors/vscode` is a VS Code extension with syntax highlighting that starts `rustyswift lsp`. It
is not on the Marketplace yet; install it from the directory:

```sh
cd editors/vscode
npm install
npx @vscode/vsce package --skip-license
code --install-extension rustyswift-0.1.0.vsix
```

Setup for other editors, such as Neovim and Helix, is in [Editor setup](docs/book/editors.md).

## Project status

RustySwift is pre-1.0. What exists today:

- A lexer and parser for a large Swift subset, and a lowering straight to rustc's AST.
- Rustc's type checker, borrow checker and codegen, with diagnostics rewritten into Swift terms
  and spans, debug info and runtime traps that point at the `.swift` source.
- A runtime (`rustyswift-rt`) that gives Rust's std types Swift's names and semantics, and runs
  async code.
- Classes with inheritance, protocols with associated types, typed throws, structured
  concurrency and actors, multi-file modules, libraries, packages and Rust crate interop.
- A CLI with one-command setup, a language server and a VS Code extension.
- The test suites below, which every change must pass before it is merged.

Known gaps: Swift-verified expected outputs for the conformance corpus (the `.out` files are
written by hand; [#5](https://github.com/satishbabariya/rustyswift/issues/5)), published release
binaries ([#8](https://github.com/satishbabariya/rustyswift/issues/8)), a multi-threaded executor
with `Sendable` checking, a binary module format and a package registry, and the features listed
under [Differences from Swift](#differences-from-swift). GitHub Actions workflows exist but do not
currently run, so the suites are run locally. The compiler depends on unstable rustc internals, so
each version is tied to one nightly ([toolchain bumps](docs/maintainers/toolchain-bump.md)). The
plan to "production ready" is in [docs/ROADMAP.md](docs/ROADMAP.md).
[docs/REVIEW.md](docs/REVIEW.md) is an adversarial review written on the first day of the project;
many of the problems it lists have since been fixed.

## Tests

Build with `cargo build` (`rustup` picks up the pinned nightly from `rust-toolchain.toml`), then
run the suites from the repository root. `scripts/ci-local.sh` runs every step of the CI
(`.github/workflows/ci.yml`, read by the script, so the two cannot drift apart); `--list` shows
the steps, `--keep-going` runs past a failure. The suites one by one:

| command | what it checks |
|---|---|
| `cargo test -p rustyswift-syntax -p rustyswift-rt -p rustyswiftc -p rustyswift` | unit tests: parser, runtime, diagnostics rewriting, CLI |
| `./tests/run.sh [filter]` | end to end: about 230 programs in `tests/run/` with expected output, warnings or traps, about 120 programs in `tests/fail/` that must fail with given Swift-worded errors, and the implicit-copies run |
| `./tests/conformance/run.sh` | about 230 programs that are also valid Swift, compared with Swift's output (known failures in `xfail.txt`) |
| `./tests/docs/run.sh` | every code sample in `docs/book` compiles and runs (or fails) as the text says |
| `./tests/modules/run.sh` | multi-file modules, libraries and packages |
| `./tests/apps/run.sh` | larger apps: multi-file packages of 300 to 800 lines each, with library packages, built from scratch and run |
| `./tests/interop/run.sh` | Rust crates: serde from crates.io, proc-macro derives, attribute macros, crate paths |
| `./tests/threads/run.sh` | the threaded executor: `tests/threads` at `--threads` 1, 2 and 4, and the async programs of `tests/run` and `tests/conformance` at `--threads 1` |
| `./tests/stdlib/run.sh` | standard-library coverage probes, kept in sync with [stdlib coverage](docs/book/reference/stdlib-coverage.md) |
| `./tests/lsp/run.sh` | scripted language server sessions |
| `./editors/vscode/test.sh` | the VS Code extension's manifest, grammar and keyword lists |
| `cargo clippy --workspace --all-targets -- -D warnings` | lints; the ones allowed are in `Cargo.toml` (`[workspace.lints.clippy]`) |
| `./scripts/check-rustc-api.sh` | the rustc compiler API is used only in the allowed files |
| `./tests/bench/scale.sh --check` | compile-time scaling: 4x the code takes at most 6x the time and memory |
| `./tests/robustness/ice.sh` | no internal compiler error on any program in the repository or the fuzz corpus |
| `./tests/robustness/stack_budget.sh` | the compiler's stack use per level of a deeply nested or chained expression stays within a budget |
| `cargo run -p rustyswift-fuzz --profile fuzz -- parse --time 60` | fuzz the lexer and parser |
| `./tests/bench/run.sh` | benchmarks against hand-written Rust (not a gate; timings are noisy) |

## Repository layout

| path | contents |
|---|---|
| `crates/rustyswift-syntax` | lexer, parser, AST (no rustc dependency) |
| `crates/rustyswiftc` | the compiler: rustc driver, declaration index, lowering, diagnostics |
| `crates/rustyswift-rt` | the runtime library linked into every program, including the async executor |
| `crates/rustyswift` | the `rustyswift` CLI and language server (stable Rust, no rustc dependency) |
| `crates/rustyswift-fuzz` | a dependency-free fuzzer for the front end |
| `editors/vscode` | the VS Code extension |
| `examples/`, `tests/` | example programs and the test suites above |
| `scripts/` | `install.sh`, `package.sh`, `check-rustc-api.sh`, `ci-local.sh`, `compile-bench.sh` |
| `docs/` | the book, design notes and proposals, roadmap, review, research notes |

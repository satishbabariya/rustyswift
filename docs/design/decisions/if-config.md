# Conditional compilation: `#if` / `#elseif` / `#else` / `#endif`

**Decision.** `#if` is Swift's conditional compilation, evaluated by the parser against the build
configuration of the rustc session. The parser parses every branch of a block (so a syntax error in
an inactive branch is reported, as Swift requires) and keeps only the active branch's
declarations, statements, switch cases or member accesses, spliced in where the block was.
Nothing after the parser (the index, the type environment, the passes, the lowering, `--ide-facts`)
ever sees an inactive branch; there is no `#if` node in the AST.

```swift
#if os(Linux)
let separator = "/"
#elseif os(Windows)
let separator = "\\"
#endif

struct Logger {
    #if DEBUG
    func trace(_ s: String) { print(s) }
    #endif
}
```

**Why not `#[cfg(…)]`.** Lowering each branch to a `#[cfg]` item would need the whole frontend
(index, inference, overloads, hoisting, the type environment) to carry and reason about all
branches at once: two `let a` declarations of different types, members that exist on one target
only, switch cases (which have no cfg in Rust's `match` arms that RustySwift could target without
duplicating the whole `match`), and statements that rustc's cfg cannot express. Swift itself
evaluates `#if` before type checking, and the frontend runs inside the rustc session, where the
target's cfg is already known. So evaluating in the frontend is both simpler and Swift's semantics.

**Where.** `crates/rustyswift-syntax/src/ifconfig.rs` holds the configuration (`BuildConfig`, a
thread-local set with `with_build_config`, like the module's operator table) and the Swift names;
`parser/ifconfig.rs` parses blocks and conditions. A block is accepted:

- around declarations at the top level and in struct, class, enum (cases too), extension and
  protocol bodies (`parse_member_list`);
- around statements and local declarations in any statement list (`parse_stmt_into`), which
  includes the top level of `main.swift`;
- around the cases of a `switch` (`parse_switch_cases`; in a case body, an `#if` whose first
  branch starts with `case`/`default` ends the body, as in Swift);
- around postfix member accesses after an expression (Swift 5.5): an `#if` whose branch starts
  with `.` continues the expression (`parse_postfix_suffixes`), each branch's suffixes applied to
  the same base.

Each directive and its condition are on a line of their own ("extra tokens following conditional
compilation directive" otherwise). `#if` elsewhere in an expression is an error.

**The configuration** is built by the driver (`build_config` in `main.rs`), from the session:

- `os`, `arch`, `_endian`, `_pointerBitWidth`, `targetEnvironment` come from the session's cfg
  (`target_os`, `target_arch`, `target_endian`, `target_pointer_width`, `target_abi`), mapped to
  Swift's names (`aarch64` → `arm64`, `x86` → `i386`, `powerpc64` little-endian → `powerpc64le`,
  `macos` → `macOS`/`OSX`; abi `sim` → `simulator`, `macabi` → `macCatalyst`).
- Custom conditions are `-D NAME` (or `-DNAME`) on `rustyswiftc`, and `DEBUG` when the session has
  `debug_assertions` (a build without `-O`). That is how `rustyswift build`/`run`/`test` already
  choose debug (`-g`) versus `--release` (`-O`), so `DEBUG` follows the CLI's profile with no
  extra flag. `rustyswift build|run|test -D NAME` passes the flag to the root module's compile.
  `-D` was rustc's `--deny`; it stays so for `-D warnings` and a value that is not a Swift
  identifier (`-D clippy::all`, and RustySwift's own `-D implicit-copy`, taken first). `-D NAME=1`
  is Swift's error. A package manifest has no build-settings section, so there are no per-package
  conditions.
- `canImport(M)`: `std`, `core`, `alloc` (any path in them, not checked further) and `Swift`; an
  `--extern` crate (a package's dependencies, `--deps` crates); the crate being compiled; a
  `lib<M>.rlib`, `lib<M>-*.rlib` or `lib<M>.rustyswiftmodule` in a `-L` directory. A `_version:`
  argument is accepted and not compared.
- `swift(…)` compares with **5.10** and `compiler(…)` with **6.0**: RustySwift implements the
  Swift 6.0 compiler's language (typed throws, `~Copyable`, `consume`, `if`/`switch` expressions)
  in the Swift 5 language mode that Swift 6 compilers default to (no strict-concurrency
  checking). swiftc 6.4 agrees on every conformance program using them.
- `hasFeature(…)` is false (no upcoming-feature flags); `hasAttribute(X)` is true for the Swift
  attributes the lowering accepts; `_runtime(_Native)` is true, `_ObjC` false;
  `_hasAtomicBitWidth(_N)` is true up to the pointer width.

Without a driver (the syntax crate's tests, `rustyswift-parse`, the fuzzer), the configuration is
the host with no conditions. The editor (`rustyswift lsp`) parses its outline and navigation with
the host and `DEBUG`, as its checks compile a debug build.

**Diagnostics** are swiftc's: "invalid conditional compilation expression" (an unknown function,
with a note listing the known ones, or a non-condition such as `1`), "expected '&&' or '||'
expression", "'os' requires a single unlabeled argument for the operating system", "'canImport'
requires a module name", "incomplete condition in conditional compilation directive", "expected
#else or #endif at end of conditional compilation block", "further conditions after #else are
unreachable", "unexpected conditional compilation block terminator", "unexpected 'if' keyword
following '#else' conditional compilation directive; did you mean '#elseif'?". An unknown
`os`/`arch`/`targetEnvironment` name is a warning, as older swiftc gave it ("unknown operating
system for build configuration 'os'"), with a "did you mean 'Linux'?" suggestion (Rust spellings
such as `aarch64`, `amd64` map to Swift's), and is false.

**Module interfaces** hold only the active declarations. The parser records the directives and
inactive branches as whole-line source ranges (`File::inactive`), and `module::interface`, which
copies each public declaration's source text, leaves those ranges out. A client therefore sees the
library as it was compiled, whatever its own `-D` flags or `canImport` answers, and an interface
never contains `#if`.

**Deviations from Swift.** Conditions describe the Rust target. `DEBUG` needs no build setting.
`operator`/`precedencegroup` declarations are collected from all of a module's tokens before
parsing, so one inside an inactive branch still declares its precedence. `imported_modules` (the
driver's scan for library interfaces to load operators from) also sees imports in inactive
branches; a missing one is skipped there.

# RustySwift roadmap: what "production ready" means

RustySwift is a Rust dialect with Swift syntax ("Rust core"). It is production ready when all of the following hold. Each item maps to GitHub issues.

## 1. Correct: never silently wrong
- [x] Numeric conversions trap instead of wrapping.
- [x] Integer literals are `Int` (i64) unless the context says otherwise (#1).
- [x] Member and throws resolution is type-directed, not name-guessed (#2).
- [x] Strings: grapheme `count`, canonical `==`/hash (#4).
- [x] Arithmetic overflow traps, in debug and `--release` builds alike; `&+`, `&-`, `&*` wrap.
- [x] Conformance corpus at a 100% pass rate or every failure tracked: 210 programs in `tests/conformance` (three rounds, #155, #219); remaining failures are listed in `xfail.txt` with an issue each.
- [ ] Conformance outputs verified against a real Swift toolchain, not only reasoned by hand (#5).

## 2. Complete: the v1 language
- [x] defer, subscripts, setters/observers, operator functions and references, variadics, `for case`, `fallthrough` (#6).
- [x] Classes, i.e. reference types with an explicit Rust-core mapping (#7, #59): no inheritance, see [docs/book/reference/classes.md](book/reference/classes.md).
- [x] Access control, multi-file modules, library modules, `rustyswift.toml` packages, importing Rust crates (#10): see [docs/book/reference/modules.md](book/reference/modules.md). A binary module format, versions and a package registry remain.
- [x] Protocols with associated types, `where` extensions, conditional conformances, `some P`, `any P` values and arrays, protocol subscripts, statically dispatched extension members.
- [x] Top-level variables usable from functions, as Swift script globals (#220); `static var`; a library's public globals (#241).
- [x] async/await on a runtime-agnostic Future mapping: a deterministic single-threaded executor, `Task`, `async let`, task groups, actors, async protocol requirements (#245, #248, #250, #253, #254); see [Concurrency](book/reference/concurrency.md).
- [ ] Concurrency v1.1: `AsyncSequence`, `AsyncStream`, continuations; later a multi-threaded backend with `Sendable` checking and `Sendable` classes (`Arc`). Sendable classes and `@Sendable` closures, and an opt-in threaded executor (`--threads N`, `[async] threads`), are done; actors on their own queues remain ([proposal](design/proposals/multithreaded-concurrency.md) §8).
- [x] Generic and subscript gaps (#233, #234, #235).

## 3. Usable
- [x] Every diagnostic is in Swift terms and points at RustySwift source only (#3); generated code compiles without rustc warnings, and unused values are reported in Swift wording (#189, #202).
- [x] Debug info maps to .swift lines, and runtime traps report the `.swift` file, line and column.
- [x] Derive macros (serde etc.) and attribute macros work on RustySwift items (#9, #87): see [Rust interop](book/reference/rust-interop.md#attributes).
- [x] Language reference and a tutorial in `docs/` ([docs/book](book/README.md)), with every sample compiled and run (`tests/docs/run.sh`).
- [x] `rustyswift build | run | test | setup` CLI with one-command setup of the pinned toolchain (`rustyswift setup --bundle` tested in a clean environment).
- [ ] Release binaries published on GitHub (#8): the tarball builds with `scripts/package.sh`; publishing needs a `v*` tag pushed by a maintainer once CI runs.
- [x] `--help`/`--version` on every subcommand (#236).
- [x] Editor support: `rustyswift lsp` (diagnostics, symbols, go-to-definition, hover) and a VS Code extension in `editors/vscode` ([design](design/lsp.md), [Editor setup](book/editors.md)).

## 4. Robust
- [ ] CI on every PR: unit, end-to-end and conformance tests. The workflow exists (`.github/workflows/ci.yml`) but cannot run until the account's Actions billing is fixed; until then every merge is gated locally on the same suites.
- [x] Parser fuzzing (`fuzz/`) and an ICE sweep: `tests/robustness/ice.sh` compiles a 450-program corpus with 0 internal compiler errors.
- [x] Mutation sweep: `tests/robustness/mutate.sh` (`rustyswift-fuzz mutate`, fixed seed) compiles 6000 edited copies of the test programs (tokens, statements, types, identifiers and literals deleted or swapped) with no ICE, no hang and no rustc error that names generated code (`ts_…`, `__…`, `rustyswift_rt::…`).
- [x] Toolchain bump procedure documented and tested; rustc API use kept inside the driver, `rb.rs`, `lower/` and `diagnostics/` ([docs/maintainers/toolchain-bump.md](maintainers/toolchain-bump.md), checked by `scripts/check-rustc-api.sh`).

## 5. Scale: projects of millions of lines with many dependencies
Measured with `tests/bench/scale.sh` (synthetic modules of ~310 lines per file).
- [x] Compile time and memory grow linearly with a module's size: a 93k-line, 300-file module went from 82 s / 6.8 GB to 36 s / 1.9 GB (file imports and overload linking were quadratic).
- [x] A package's independent dependencies compile in parallel (`RUSTYSWIFT_JOBS`), and debug builds are incremental (rustc's `-C incremental`): a one-line change in a 31k-line module rebuilds in ~3 s instead of ~8 s.
- [x] A compile-time benchmark: `scripts/compile-bench.sh` builds the apps of `tests/apps` (from scratch, then after an edit) and the benchmark programs, and splits each build's time into our parse, our lowering, rustc's analysis and code generation, with the peak memory. Code generation is most of it; a debug build uses 32 codegen units (a clean 31k-line module builds ~10% faster, an edit rebuilds as fast) and a trial lowering of `--implicit-copies` that copied nothing is kept rather than lowered again (lowering a 31k-line module: 0.70 s to 0.40 s).
- [x] Module qualifiers pick between libraries that declare the same name (`Metric.convert`, `Imperial.Length`, a library's globals).
- [ ] Frontend lowering throughput (~16 µs per line today, from ~35) and per-module memory (~20 KB per line): profile and cut. Most of a build is now rustc's own type checking and code generation of the lowered crate.
- [x] Large modules (from 256 KB of source) use rustc's parallel front end (`-Z threads`, up to 8; `RUSTYSWIFT_THREADS` overrides, `1` turns it off): a 31k-line module builds in ~4.2 s instead of ~5.3 s on 4 cores.
- [x] Dependencies from git (`{ git = "…", tag | branch | rev = "…" }`) and a lock file (`rustyswift.lock`) pinning each one, so a build is reproducible; `rustyswift update`, `--locked`.
- [x] A package rebuilds when a dependency moves to another checkout or its flags change (fingerprints, not only timestamps).
- [x] Semantic versions over a repository's tags (`version = "^1.2"`).
- [x] Version unification across the graph: two requirements on one package share the newest version both allow.
- [ ] A package registry.
- [x] Several modules (targets) in one package, like SwiftPM targets, so a big codebase splits into crates that build in parallel and incrementally (`[targets]`).
- [ ] Interface changes that do not change the public API do not rebuild clients (hash the `.rustyswiftmodule`, not the `.rlib`'s timestamp).
- [x] A scaling gate, run by CI: `tests/bench/scale.sh --check` fails when 4x the code takes more than 6x the time or memory (today 4.5x / 2.9x).
- [x] A package-graph benchmark: `tests/bench/graph.sh [npkgs] [nfiles]` generates library packages that each depend on three earlier ones (a chain through all of them) and an app, and times the clean build, a no-op rebuild and rebuilds after implementation changes. 60 packages / 152k lines on 4 cores: 51 s clean, 0.1 s no-op, 14 s after an implementation change in the bottom package (all 60 rebuild, incrementally), 7 s after one in the middle.
- [ ] A real-world-shaped corpus (hundreds of packages, deep dependency graph) built in CI-like conditions, with time and memory budgets that fail the gate when exceeded.

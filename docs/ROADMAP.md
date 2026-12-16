# tswift roadmap: what "production ready" means

tswift is a Rust dialect with Swift syntax ("Rust core"). It is production ready when all of the following hold. Each item maps to GitHub issues.

## 1. Correct: never silently wrong
- [x] Numeric conversions trap instead of wrapping.
- [ ] Integer literals are `Int` (i64) unless the context says otherwise (#1).
- [ ] Member and throws resolution is type-directed, not name-guessed (#2).
- [ ] Strings: grapheme `count`, canonical `==`/hash (#4).
- [ ] Conformance corpus of 50+ programs at a 100% pass rate, or every failure an accepted, documented deviation (#5).
- [ ] Arithmetic overflow traps everywhere, including inside the runtime.

## 2. Complete: the v1 language
- [ ] defer, subscripts, setters/observers, operator functions and references, variadics, `for case`, `fallthrough` (#6).
- [x] Classes, i.e. reference types with an explicit Rust-core mapping (#7, #59): no inheritance, see [docs/book/reference/classes.md](book/reference/classes.md). `Sendable` classes (`Arc`) remain.
- [x] Access control, multi-file modules, library modules, `tswift.toml` packages, importing Rust crates (#10): see [docs/book/reference/modules.md](book/reference/modules.md). A binary module format, versions and a package registry remain.
- [ ] async/await on a runtime-agnostic Future mapping.

## 3. Usable
- [ ] Every diagnostic is in Swift terms and points at tswift source only (#3).
- [ ] `tswift build | run | test` CLI with one-command setup of the pinned toolchain, plus release binaries (#8).
- [x] Derive macros (serde etc.) and attribute macros work on tswift items (#9, #87): see [Rust interop](book/reference/rust-interop.md#attributes).
- [ ] Debug info maps to .tswift lines (already true), and panics show tswift locations.
- [x] Language reference and a tutorial in `docs/` ([docs/book](book/README.md)), with every sample compiled and run in CI (`tests/docs/run.sh`).

## 4. Robust
- [ ] CI on every PR: unit, end-to-end and conformance tests.
- [ ] Parser fuzzing with no panics, and the lowering never ICEs rustc on any parsed input (an internal error is a bug).
- [ ] Toolchain bump procedure documented and tested; rustc API use kept inside `rb.rs` and `lower/`.

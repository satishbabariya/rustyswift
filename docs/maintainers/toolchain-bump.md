# Bumping the Rust toolchain

rustyswiftc is a rustc driver. It links rustc's internal crates (`rustc_ast`, `rustc_driver`, …),
which are unstable and change with every nightly, so RustySwift pins one nightly in
`rust-toolchain.toml`. This page covers where that API is used, the bump procedure, what to
re-run afterwards, and the breakages to expect.

## Where the rustc API is used

Only these files may use a `rustc_*` crate. `scripts/check-rustc-api.sh` enforces it, and
`cargo test -p rustyswiftc` runs that script (`crates/rustyswiftc/tests/rustc_api.rs`), so the gate
fails on a new use anywhere else.

| file | what it uses |
|---|---|
| `crates/rustyswiftc/src/main.rs` | the driver: `rustc_driver` entry point, `Callbacks`, `interface::Config`, session options, early diagnostics, emitting our own diagnostics |
| `crates/rustyswiftc/src/module.rs` | multi-file modules and library interfaces: the `Session`, the source map, `BytePos`/`Span`, `--extern` locations, output file names |
| `crates/rustyswiftc/src/tokens.rs` | synthesized token streams for lowered items (`LazyTokenStream`, `rustc_parse::Parser` for items built from source text) |
| `crates/rustyswiftc/src/rb.rs` | the AST builder: every `rustc_ast` node, token and literal is built here |
| `crates/rustyswiftc/src/lower/` | the lowering; it builds the AST through `rb.rs`, and names `rustc_ast` node kinds (`ExprKind`, `PatKind`, `TyKind`) and `rustc_span::Span` |
| `crates/rustyswiftc/src/diagnostics/` | rustc's diagnostics rendered in Swift terms: a custom emitter, `MultiSpan`, `ErrorOutputType`, and text rewrites of rustc's messages (`text.rs`) |
| `crates/rustyswiftc/src/ide.rs` | `--ide-facts` for `rustyswift lsp`: a HIR visitor (`intravisit::Visitor`, `nested_filter::OnlyBodies`, `hir_visit_all_item_likes_in_crate`), `TypeckResults` (`qpath_res`, `type_dependent_def_id`, `field_index`, `expr_ty_opt`, `node_type_opt`), `def_ident_span`, the source map, and type printing (`with_no_trimmed_paths!`, `with_no_visible_paths!`) |

`rustyswift-syntax`, `rustyswift-rt` (the runtime, which links into user programs), `rustyswift` (the CLI)
and `rustyswift-fuzz` must not use the rustc API. The runtime is compiled by `crates/rustyswiftc/build.rs`
with the same rustc as rustyswiftc, so it needs no changes for a bump unless the standard library it
uses changes.

When you add code that needs the rustc API, put it in `rb.rs` if `lower/` would otherwise build a
node or token by hand. A constructor in one place means one fix per bump.

## Unstable features the generated code enables

Every program rustyswiftc compiles is a Rust crate with these crate attributes
(`Lcx::crate_attrs`, `lower/mod.rs`). Each is a dependency on a nightly-only feature that a bump
can break.

| feature | enabled | why | what replaces it if it is removed or changes |
|---|---|---|---|
| `deref_patterns` (with `allow(incomplete_features)`) | always | matching inside the payload of an `indirect` enum case: the payload is a `Box<T>`, and a sub-pattern that is not a plain name or `_` becomes `deref!(pat)` (`PatKind::Deref`, `lower/pat.rs`, #139) | bind the payload to a fresh name in the pattern and match the inner pattern in the arm, as `if let pat = *name` in a match guard or a nested `match`. Arms then need fall-through to the next arm (a labelled block), so it is more code, not a redesign. `box_patterns` is no alternative: it is also unstable. |
| `thread_local` | only in a crate that has global variables that functions use (#220) | the `#[thread_local] static __tsG: __TsGlobals` that holds the global cells | the stable `thread_local!` macro with a `const` initializer, with each access going through `__tsG.with(\|g\| g.x.get(…))`. The runtime API (`Global<T>`) stays the same; only the lowering of the cell base changes. Each access gets a little slower (`LocalKey::with`). |
| `rustc_private` | in rustyswiftc itself (`main.rs`), not in generated code | linking rustc's crates | none: rustyswiftc is a rustc driver |

The generated code is edition 2024 and also relies on features that are stable there: let
chains, `async fn`, `impl Trait` in return position, and `!` as a function's return type. The
driver passes `--edition 2024 -C overflow-checks=on` and no `-Z` flags.

Removing a feature attribute from `crate_attrs` and running `tests/run.sh` and
`tests/conformance/run.sh` shows every program that depends on it.

## The procedure

1. **Pick the nightly.** Use the newest nightly that has the `rustc-dev` component; not every
   nightly ships it. A nightly is named for the day after its commit: `nightly-2026-12-16` is
   `rustc 1.102.0-nightly (2c3183f9c 2026-12-15)`.

   ```sh
   rustup toolchain install nightly-YYYY-MM-DD --profile minimal -c rustc-dev,llvm-tools-preview,rust-src
   ```

   If the install says a component is unavailable, try an earlier day.
2. **Work in a separate worktree with its own target directory.** The rustc crates in `target/`
   belong to one toolchain, and mixing them gives confusing errors.

   ```sh
   git worktree add ../rustyswift-bump origin/main && cd ../rustyswift-bump
   sed -i 's/^channel = .*/channel = "nightly-YYYY-MM-DD"/' rust-toolchain.toml
   cargo build -p rustyswiftc 2>&1 | tee bump.log
   ```
3. **Fix the compile errors**, file by file. Expect them in the order of the table above:
   `main.rs`, `diagnostics/`, `rb.rs`, `tokens.rs`, and only rarely in `lower/`. To see how an
   API changed, read the new compiler source:
   `$(rustc --print sysroot)/lib/rustlib/rustc-src/rust/compiler/` (from the `rustc-dev`
   component). `git log -S<name>` in a rust-lang/rust checkout finds the PR that made the change.
   Port to the new API; don't add compatibility shims, because only one toolchain is ever
   supported.
4. **Run the whole gate** (below). A clean build is not enough: rustc can change what it accepts
   in the generated code, or the wording of a message that `diagnostics/text.rs` rewrites.
5. **Update the pin everywhere it is written.** Find the occurrences with
   `git grep -n 'nightly-20'`:
   - `rust-toolchain.toml`
   - `README.md` (the install layout)
   - `docs/research/rustc-ast-and-driver.md` (the pin and its rustc version, at the top and in
     the build section).

   `scripts/install.sh`, `scripts/package.sh` and `rustyswift setup` read `rust-toolchain.toml` and
   need no edit. Then reinstall (`scripts/install.sh`) and check that `rustyswift --version` shows the
   new toolchain.
6. **Open a PR that does only the bump**, with the list of breakages and fixes in its
   description. Add any new kind of breakage to the table below.

## What to re-run

The full gate, in this order (each step needs the previous one to pass):

1. `cargo test -p rustyswift-syntax -p rustyswift-rt -p rustyswiftc -p rustyswift`. This includes the
   rustc-API boundary check and the runtime's tests, which run against the new standard library.
2. `./tests/run.sh`: end-to-end programs, expected compile errors (`tests/fail`) and traps.
3. `./tests/conformance/run.sh`: the Swift conformance programs (`xfail.txt` must not change).
4. `./tests/docs/run.sh`: every sample in the book, including the error and trap texts.
5. `./tests/interop/run.sh`: Rust crates from crates.io (rustc changes can break their builds).
6. `./tests/modules/run.sh`: multi-file modules, libraries and their interfaces, packages.
7. `./tests/lsp/run.sh`: `rustyswift lsp` sessions, including check-only compiler runs.
8. `./tests/apps/run.sh`: larger multi-file apps and libraries; prints build and run times.
9. `./tests/stdlib/run.sh`: standard-library coverage probes (`tests/stdlib/missing.txt` must not
   grow).

Also run these:
- `tests/robustness/ice.sh`: no internal compiler errors on any program we have. A new rustc can
  ICE on an AST it used to accept, for example because of a node id or span invariant.
- `tests/robustness/stack_budget.sh`: rustc's own passes recurse once per level of the AST we give
  them, so a new rustc can need more stack for a deep program. If it fails, see `COMPILER_STACK` in
  `crates/rustyswiftc/src/main.rs`.
- `scripts/install.sh` into a temporary directory, then run a program through the installed
  `rustyswift`. This checks the rpath to `librustc_driver-*.so` and the runtime rlib that `build.rs`
  compiles.

## Common breakages and their fixes

These come from real builds. The first block is a dry run made on 2026-12-16: rustyswiftc at the
pinned `nightly-2026-12-16` was built against `nightly-2026-09-15`, three months earlier. It
failed with 15 errors. Read in reverse, they are the API changes between those two nightlies,
which is what a three-month bump looks like.

| area | symptom | fix |
|---|---|---|
| driver entry point | `cannot find function compiler_entrypoint in crate rustc_driver` | `rustc_driver::run_compiler` became `compiler_entrypoint` (same arguments); it is called inside `catch_with_exit_code` in `main.rs` |
| early diagnostics | `no ErrorOutputType in rustc_session::output` | `ErrorOutputType` moved from `rustc_session::config` to `rustc_session::output`; follow the compiler's "similar name" help |
| emitter construction | `HumanReadableErrorType` has no field `no_graphics`; `AnnotateSnippetEmitter` has no method `no_graphics` | the fields of the human-readable output options change often; take the new field list from the struct and pass it through to the emitter builder (`diagnostics/mod.rs::emitter`) |
| `MultiSpan` | no method `span_context` / `push_span_context` | the secondary-span API was reworked; port `diagnostics/mod.rs` (the span relabelling) to the new accessors |
| driver diagnostics | ``match` arms have incompatible types`` where `Diag`s are built per `Level` (`main.rs`) | `Diag` constructors changed their return types; build all the levels with the same constructor |
| tokens | no `IdentKind` in `rustc_ast::token` (`TokenKind::Ident(sym, IdentKind::Normal)`) | the second field of `TokenKind::Ident` changed from `IdentIsRaw` to `IdentKind`; fix `Rb::tok_ident` only, since every identifier token goes through it |
| HIR visitor | `visit_qpath`/`walk_qpath` take a different number of arguments; `hir_visit_all_item_likes_in_crate` or `typeck_body` renamed | the HIR visitor's signatures change every few months; port `ide.rs` (one visitor), then run `tests/lsp/run.sh nav` |
| lazy tokens | no `LazyTokenStream` in `rustc_ast::tokenstream` | `LazyAttrTokenStream` was renamed `LazyTokenStream`; `tokens.rs` is the only user |
| AST node shapes | `TyKind::Ref takes 2 arguments but 3 were supplied`; `Param` has no field `has_const_keyword` | a node gained or lost a field; fix the constructor in `rb.rs` (`ty_ref`, `ty_static_ref`, `param`) |

Other kinds of breakage to expect:
- **rustc's message wording changes.** `diagnostics/text.rs` rewrites rustc's messages into
  Swift terms by matching their text. A reworded message is shown in Rust terms again, and the
  `// error:` expectations in `tests/fail`, `tests/modules/fail` and the book fail. Update the
  pattern in `text.rs`, not the expectation.
- **A feature used by the generated code changes** (see the table above). `deref_patterns` is
  still marked incomplete, so its syntax (`deref!(p)`) or its behaviour can change. A program with
  an `indirect` enum in `tests/run` fails to compile when it does.
- **A new lint warns on generated code.** The user sees a warning about code they did not write.
  Add the lint to the `allow` list in `Lcx::crate_attrs`, or change the lowering so the lint does
  not fire.
- **A stricter AST check ICEs**, for example on node ids, spans, or missing tokens.
  `tests/robustness/ice.sh` finds these; the fix is usually in `rb.rs` (`DUMMY_NODE_ID`
  placement) or `tokens.rs`.
- **A standard library change in the runtime.** A newly deprecated or renamed `std` API used by
  `rustyswift-rt` breaks `build.rs`'s compilation of the runtime.

## History

| date | from → to | result |
|---|---|---|
| 2026-12-16 | `nightly-2026-12-16` → newest available | no newer nightly with `rustc-dev` existed; the pin stays. Dry run against `nightly-2026-09-15`: 15 errors, listed above. Two of them were in `lower/` (an identifier token and a `&'static` type built by hand); they now go through `rb.rs`. |

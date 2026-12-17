# rustyswift: adversarial review (2026-12-16, toolchain nightly-2026-12-16 / rustc 1.102.0-nightly)

Short version: **the plumbing works, but the premise is in trouble.** Building `rustc_ast` in memory
is sound. Spans, diagnostics and DWARF all land in the `.swift` file, and the compile overhead
is negligible. The trouble is the deal offered to users. "Swift syntax" promises the Swift
semantics people rely on most: value semantics with CoW, Unicode-correct strings, trapping
conversions, overloading and implicit Optional promotion. A frontend with no types can't
provide any of these. So the heuristics either miscompile silently or hand back Rust errors
about code the user never wrote.

Every claim below marked *(verified)* was compiled and run with `target/debug/rustyswiftc`. rustc paths
are relative to `$(rustc +nightly-2026-12-16 --print sysroot)/lib/rustlib/rustc-src/rust/compiler`.

## 0. State of the tree

- Out of the box, `tests/run.sh` passes **0/14**. `runtime_dir()` (`rustyswiftc/src/main.rs`) looks for
  `librustyswift_rt.rlib` next to the executable. This cargo puts it at
  `target/debug/build/rustyswift-rt/<hash>/out/librustyswift_rt-<hash>.rlib`, and that file is a *metadata stub*.
  Copying it gives "only metadata stub found for `rlib` dependency". With a hand-built runtime
  (`rustc --crate-type rlib crates/rustyswift-rt/src/lib.rs`), the suite reached 9/14 during the review
  while the code was still changing underneath. Fix runtime discovery first. Nobody can test anything until then.
- The `.out` files are hand-written. One of them asserted `Some(7)` for `try?` during the review,
  which is not what Swift prints. **Generate golden outputs with a real `swiftc`.**
- DESIGN says "all rustc AST construction [is] kept in `lower/build.rs`, so a toolchain bump touches one file."
  That file does not exist. `rb.rs` holds 105 builders, but `lower/*.rs` still uses `rustc_ast` types
  directly in about 130 places (`r::GenericArgs::AngleBracketed`, `r::PathSegment`, …).

## 1. Architecture viability

**Coupling and churn.** The hook point (`Callbacks::after_crate_root_parsing`,
`rustc_driver_impl/src/lib.rs:126`, invoked at `:296`) is small and stable-ish. The problem is
`rustc_ast` itself, the most churned public surface of rustc: in the last year `P<T>` became
`Box<T>`, idents moved into `ItemKind` variants, and the `Fn`/`FnDecl` layout and the token kinds changed.
Clippy, Miri, rustfmt, cg_clif and cg_gcc cope because they are **in-tree subtrees**: whoever breaks the
API fixes them in the same PR. Out-of-tree drivers (Kani, rust-gpu, Prusti, Creusot, Flux) pin a nightly
and pay with lag. Kani bumps on a regular cadence with dedicated effort. rust-gpu has sat on
months-old nightlies. Expect a few hours to a few days per quarterly bump. You will never be on a
toolchain your users already have.

**Distribution.** Users need the exact nightly + `rustc-dev`. The `rustyswiftc` binary links
`librustc_driver-*.so` (159 MB, verified via `ldd`) through an rpath to the toolchain. The only proven
model is Kani's: `cargo install rustyswift && rustyswift setup` downloads the pinned toolchain plus a runtime
rlib built by that same toolchain. **There is no stable path for this architecture.** `rustc_public`
is analysis-only: its driver hooks `after_analysis` (`rustc_public/src/rustc_internal/mod.rs:169,231`),
and it has no AST or HIR injection. Nobody will stabilize `rustc_ast` for a "custom frontend" hook.
The only stable route is a **proc-macro frontend** (`rustyswift::module!("x.swift")` or an inline `rustyswift!{…}`).
Swift mostly lexes as Rust tokens, and `proc_macro::Span::{line,column,file}` give back the layout
information the parser needs for newline and operator-whitespace rules. Diagnostics get worse, but you
get stable Rust, Cargo for free, and rust-analyzer expansion. Prototype it.

**Compile time.** Not an issue: a small probe program compiles in about 0.08 s (debug) and 0.15 s (`-O`), so
it's all rustc. The costs that matter are structural. There is one `.swift` file per crate, so no modules
and no multi-file targets. The `-Zunpretty`/`--pretty` path also returns *before* the callback
(`rustc_driver_impl/src/lib.rs:282-293`), so it pretty-prints the empty stub.

**Debugging.** It works. The DWARF line table names `p1.swift` with correct lines (verified with
`objdump --dwarf=decodedline`). Some ranges map to `<rustyswift-stub>`, the stub crate root (14 entries in
a 7-line program), and others map to line 0. Variables and types show up in the debugger as
Rust (`__p1`, `Vec<i64>`, `Option<i64>`).

**IDE.** rust-analyzer can't read `.swift`. The cheap win is an LSP that runs `rustyswiftc --error-format=json`:
you get real type and borrow errors on `.swift` spans for free, which is a genuine advantage over a
transpiler. Hover and completion need types, and the only realistic source is a shadow `.rs` file plus
a span map. That is exactly the transpiler you rejected. The proc-macro route above would get these from r-a.

**Cargo and crates.** `--extern` passes through, so crates "work". But three things get in the way:
(a) Rust APIs take `&T`, while RustySwift's `&x` means `inout` (`&mut`), so you write `borrow x`;
(b) `usize` vs `Int` (`Subscript` deliberately has no `usize` impl); (c) **proc-macro derives ICE**.
Items carry `tokens: None`, and `DeriveProcMacro::expand` calls `item.to_tokens()`
(`rustc_expand/src/proc_macro.rs:109`, then `base.rs:119-121`), which panics with `missing tokens for node`
(`rustc_ast/src/tokenstream.rs:652-653`). That rules out serde, clap and thiserror. Attribute macros are fine,
contrary to `research/rustc-ast-and-driver.md` §5.4: `expand.rs:767-803` falls back to
`fake_token_stream_for_item` (`rustc_parse/src/lib.rs:251`) when tokens are missing, though every span
collapses to the item span. Use that same function to fill `tokens` for derives.

## 2. Semantic gaps from "no types in the frontend" (worst first)

**Silent miscompiles (all verified)**

1. **Numeric conversions lower to `as`** (`construct`, `is_primitive_numeric` arm). Swift traps on all of these:
   ```swift
   let x = 300;  print(UInt8(x))      // rustyswift: 44
   let n = -1;   print(UInt(n))       // rustyswift: 18446744073709551615
   print(Int(1e20)); print(Int(0.0/0.0)) // rustyswift: 9223372036854775807, 0
   ```
2. **Unconstrained integer literals fall back to `i32`.** Only a bare literal in an unannotated `let` gets `i64`.
   The fallback is hard-coded (`rustc_hir_typeck/src/fallback.rs:97`), and it is not a query you can override.
   ```swift
   print(1 << 31)                     // rustyswift: -2147483648   Swift: 2147483648
   let nums = [4, 8, 15]              // Vec<i32>
   print(nums.reduce(0) { $0 + $1 } * 1_000_000_000) // rustyswift: panics "multiply with overflow"
   ```
   Fix: give every integer literal an `i64` suffix unless an explicit type is in reach. Then add an
   `after_analysis` pass that rejects any `i32` whose span is a RustySwift literal.
3. **`String` is Unicode scalars, not graphemes**, and `==` compares bytes:
   ```swift
   print("🇨🇭".count)                  // 2 (Swift: 1)
   print("caf\u{E9}" == "cafe\u{301}") // false (Swift: true)
   ```
4. **Runtime arithmetic doesn't inherit `-C overflow-checks=on`.** Whether MIR gets overflow checks
   depends on the *defining* crate (`rustc_mir_build/src/builder/mod.rs:899-901`). If you ship
   `rustyswift-rt` as a release build, `stride`, `abs(Int.min)` and friends wrap silently. Build the
   runtime with `overflow-checks = true`.
5. **Hidden O(n) copies.** `grid[0].count` lowers to `SubscriptGet::ts_get(&grid, 0).ts_count()`, which
   clones the whole row (verified in `--emit-ast-debug`). Swift's CoW makes this free. It isn't wrong output,
   but it is silent and unbounded.

**Baffling rustc errors on valid Swift (all verified)**

| Swift | What happens | Root cause |
|---|---|---|
| `struct Counter { var count: Int }` anywhere, then `xs.count` | `E0609 no field 'count' on type Vec<i64>` | field-vs-method is decided **crate-wide by name** (`index.rs is_stored_field`) |
| `struct P { let name: String }; struct R { var name: String { "r" } }; R().name` | `E0615 attempted to take value of method` | same |
| `File.load() throws`, `Cache.load()` doesn't; `try f.load() + c.load()` | `? cannot be applied to i64` | `Index::throws` is keyed by mangled name, not by type |
| `func area(_ c: Circle)` and `func area(_ r: Rect)` | `E0428 area defined multiple times` | overloading by type is impossible when only labels are mangled |
| `enum Mode { case none }`, then `switch opt { case .none: … }` | `expected Option<i64>, found Mode` | crate-unique case beats `Optional.none` |
| `var best: Int? = nil; best = 5` | `expected Option<i64>`, *help: `Some(5)`* | promotion only for annotated declarations |
| `let s = a + b` (both `String`) and `s += a` | `expected &str, found String` | `+` is special-cased only for literals |
| `var total = 0; let add = { (x: Int) in total += x }; add(5)` | `cannot borrow add as mutable` | FnMut needs `let mut` |
| `func makeCounter() -> () -> Int { var c = 0; return { c += 1; return c } }` | `expected Box<dyn Fn>…, help: Box::new` | even with the Box, it borrows a dead local |
| `func total(_ xs: borrowing [Int]) { for x in xs {…} }` | `cannot move out of *xs`, *help: `&xs`* | uses of a borrowing param are lowered to `(*xs)` |
| `var display: String { self.name }` | `E0507 cannot move out of self.name` | `&self` receivers plus moves; Swift copies |
| `for n in names {…}; print(names.count)` | `borrow of moved value`, with a note pointing into `core/src/iter/traits/collect.rs` | design decision (see §4) |
| `func show<T>(_ x: T) { print(x) }` | `E0599 ts_describe … bounds not satisfied` | autoref specialization can't see through generics |

Pattern: every decision that needs a type (property vs method, which overload, which enum, whether
a call throws, Optional wrapping) is guessed from crate-wide name tables. The runtime already shows the
fix for subscripts and `print`: **push type-directed choices into traits and let rustc's solver decide.**
Apply the same pattern to properties: lower `x.name` to a per-name property trait that stored fields,
computed properties and the runtime all implement. Apply it to overloads (one trait per base name with
an impl per signature) and to promotion (`Into::into` into `Option` slots; `impl From<T> for Option<T>` exists).
Where that isn't possible, **error instead of guessing**. One example: require `Type.case` when there's
no expected type.

## 3. Diagnostics

Our own diagnostics look native. The problem is rustc's. They name `std::vec::Vec<i64>` (fully qualified,
because there is no prelude import), `Box<dyn Fn() -> i64 + 'static>`, `ts_describe` and `Describe<'_, T>`.
They suggest `Some(5)`, `Box::new(..)`, `&xs`, `.clone()` and `let mut`, none of which is RustySwift syntax.
Their notes point into `core` sources. The worst case is a suggestion that corrupts code:
`func show<T> T: std::fmt::Debug, T: std::fmt::Display, T: rustyswift_rt::SwiftDescription(_ x: T)`
(q7: rustc computed a where-clause insertion point from a Rust generics span).

Fix: install a wrapping emitter from `Config::psess_created` (`rustc_interface/src/interface.rs:340`)
with `DiagCtxtHandle::set_emitter` (`rustc_errors/src/lib.rs:450`). `DiagInner` exposes `messages`,
`span`, `children` and `suggestions` publicly (`rustc_errors/src/diagnostic.rs:188-197`), so you can:
(1) drop children whose spans are outside `.swift`;
(2) drop or translate *all* suggestions (`Some(x)`→`.some(x)`, `&x`→`borrow x`, `.clone()`→`copy x`, otherwise drop);
(3) rewrite type text (`i64`→`Int`, `Vec<T>`→`[T]`, `Option<T>`→`T?`, `HashMap`→`[K: V]`)
and demangle `init__label`→`init(label:)` and `__self_x`→`self.x`;
(4) map error codes to RustySwift explanations.
There is no `Translator` in this toolchain to hook, and types arrive as already-rendered strings,
so (3) is string surgery. Budget for it: it is a permanent cost, not a polish item.

## 4. Is "Swift syntax, Rust semantics" coherent?

For Swift developers it is the worst of both worlds. Their mental model is that structs and arrays
are values that copy cheaply (CoW), classes are shared (ARC), and closures capture freely and escape.
RustySwift inverts all three. `let b = a` moves. `for x in xs` consumes. Getters can't return stored
`String`s. Escaping closures need lifetimes. Classes don't exist. Even the vocabulary is inverted:
in Swift everything is `Copyable` by default, while here `Copyable` means `derive(Copy)`, and that
fails for any struct with a `String`. The surprises arrive exactly where Swift code is idiomatic,
and the explanation arrives in Rust. Rust developers, meanwhile, gain little from the syntax and lose
their tools: r-a, rustfmt, clippy lints (crate-level `clippy::all` is allowed), and docs.

It is not fatal *if* you reposition it as "a Rust dialect with Swift-flavored syntax". Then show the
ownership surface honestly: `borrow`/`consume` in signatures, no implicit `Copyable` folklore, and no
claim of Swift compatibility. As a "Swift that runs on crates.io" it will disappoint.

## 5. Prior art and competition

- **Swift itself** is closing the gap from the other side: `~Copyable`, `borrowing`/`consuming`,
  `consume`, typed throws, `~Escapable`/`Span`, and Embedded Swift. It has real Swift semantics, Apple's
  backing and C/C++ interop.
- **Hylo** has Swift-like syntax with *mutable value semantics* and no user-visible references. That is
  the coherent version of what Swift users want, but it is a research language.
- **Mojo** shows that ownership has to be designed into the syntax (`read`/`mut`/`owned`, origins),
  not bolted onto a foreign surface.
- **Vale** (generational references, regions) has stalled.
- Syntax skins like **ReasonML** over OCaml show that sharing a backend is easy and sharing
  semantics and tooling is where skins die: Reason ended up forking into ReScript.

RustySwift's only differentiator is **direct crates.io access**. That is real, but the proc-macro
derive ICE and the `&` mismatch currently undercut it.

## 6. Recommendations

**Fix before anything else**
1. Make the tests runnable on a stock checkout: runtime discovery and metadata stubs. Use a Swift-generated golden corpus.
2. Kill the silent miscompiles: checked conversions (`TryFrom` plus a trap, checked float→int), `i64`
   literals everywhere with an `after_analysis` guard against `i32`, an overflow-checked runtime,
   and either grapheme `count`/`==` or names that admit they count scalars.
3. Replace crate-wide name heuristics with trait dispatch (properties, overloads, Optional promotion),
   or with hard errors (ambiguous `.case`, `try` with a mixed callee).

**Cut** `Copyable`-as-`Copy` naming, `T(x)`→`T::from(x)` guessing for unknown types, untyped
`throws` → `Box<dyn Error>` (keep typed throws only), and the claim to be Swift.

**Milestones that prove or disprove it quickly**
- M1 (2 weeks): 50 small Swift programs (Swift book and Rosetta). Measure the share that compiles
  unchanged, the share that compiles after *ownership-only* edits, and the share whose output differs
  from `swiftc`. **Kill criterion:** under ~50% compile after ownership-only edits, or any silent diff remaining.
- M2: a 500-line program that uses `serde_json` or `regex` through Cargo (a wrapper in the style of
  `RUSTC_WORKSPACE_WRAPPER`), including one derive.
- M3: rewrite the top 20 rustc errors from M1 into Swift vocabulary.
- M4: a toolchain-bump drill of +3 months of nightlies. Measure the hours.
- In parallel, spike the proc-macro frontend. If it is within 80% of the driver's diagnostics quality,
  it wins on distribution, stability and IDE support.

**Verdict:** the driver integration is clever and works. The language contract does not. Continue only
as a research prototype under the kill criteria above. The decision that matters most is whether to keep
"no types in the frontend". If you keep it, every remaining type-directed rule must become a trait
or an error.

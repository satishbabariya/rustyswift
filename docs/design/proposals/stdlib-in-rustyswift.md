# Proposal: the standard library in RustySwift

**Status:** pilot implemented. The owner's direction is that RustySwift's standard library is
written in RustySwift, as Swift's is written in Swift. Rust's `core`, `alloc` and `std` stay
the foundation. The Swift-facing runtime, `crates/rustyswift-rt`, moves step by step into
RustySwift source that our own compiler compiles. This document gives the design, the results
of a pilot that moved one piece, what can move next and what stays in Rust, the language
features a full move still needs, and an ordered plan.

## 0. Summary

| Question | Answer |
|---|---|
| Where does the RustySwift part live? | `stdlib/*.swift`. It is compiled to a second runtime crate, `rustyswift_core`, which depends on `rustyswift_rt`. `rustyswift_rt` never depends on it. |
| How is it built? | `rustyswiftc` embeds the sources. The first time a program needs the core, the compiler compiles it with itself, into `<runtime dir>/core-<key>/`, in about 50 ms. The key hashes the compiler's, the runtime's and the core's sources. `scripts/install.sh` builds it once at install time. The compiler binary does not depend on it. |
| How do programs see it? | Each program gets `--extern rustyswift_core=…` and `use ::rustyswift_core::*;` next to the runtime's prelude. The core keeps the Rust names the call lowering already uses (`ts_min_3`, `partition__by`), so call sites do not change. |
| What moved in the pilot? | The global `min` and `max` (2, 3 and 4 arguments), `sqrt`, `pow`, `floor`, `ceil`, and `Array.partition(by:)`: 109 lines of RustySwift in `stdlib/` replace their Rust versions. |
| Did anything regress? | No. Every gate suite passes. The generated code is the same: the assembly of the affected functions is identical at `-O3`, and 11 of the 12 benchmark binaries have the same `.text` size. Benchmarks are within noise. Compile time per program is within noise. |
| What stays in Rust? | Roughly 10.4k of the runtime's 17.9k lines. That is the compiler hooks that rely on Rust trait tricks (`Cmp`, `Describe`, `Promote`, `Unref`, subscripts, concatenation, conversions), the class object model (`Rc`, `RefCell`, `Weak`, trait objects), the async executor, globals, and the generated Unicode tables. |
| What can move? | About 7.5k lines of ordinary Swift-API code: the collection algorithms, `Set`, `Dictionary`, `Array`, the numeric and `String`/`Character` APIs, and `random`. Most of it needs one or more of the language features in section 5 first. |
| Recommendation | Keep the mechanism. Next, add generic extensions of `Range`, numeric protocols and sequence parameters that accept borrows (section 5). Then move the runtime module by module in the order of section 6. Each step needs the same gate, benchmark and codegen checks as this pilot. |

## 1. Design

### 1.1 Layers

```text
Rust core / alloc / std             the foundation (unchanged)
  └─ rustyswift_rt   (Rust)         compiler hooks, object model, executor, tables, the rest of the API for now
       └─ rustyswift_core (RustySwift, stdlib/*.swift)   the Swift API written in Swift syntax
            └─ every program        --extern rustyswift_rt, --extern rustyswift_core
```

`rustyswift_core` is an ordinary RustySwift library. It is compiled by `rustyswiftc` from
`stdlib/*.swift`, with the runtime's prelude in scope like any program. It can call
`rustyswift_rt` and Rust std (`x.powf(y)`, `std.…` paths), so a piece can move without moving
everything it uses.

### 1.2 Bootstrap

The runtime is built by `rustyswiftc`'s build script, with the same `rustc`. The core cannot be
built there, because the compiler that would build it is the one being built. The options were:

| Option | Verdict |
|---|---|
| Build the core in `build.rs` | Impossible: `build.rs` runs before `rustyswiftc` exists. |
| A Cargo crate whose build script runs the `rustyswiftc` binary | Cargo has no stable way to depend on a binary (artifact dependencies are unstable), and it would add a second compiler build to every `cargo build`. |
| Check in the lowered Rust | Generated code in the repository that drifts from both the source and the compiler. |
| Compile `stdlib/*.swift` into every program | Recompiles the library in every program, and its `internal` names would mix with the program's. |
| **The compiler builds the core with itself on first use, and caches it (chosen)** | Simple, and it is never stale. The compiler binary does not depend on the core. |

How it works (`crates/rustyswiftc/src/stdlib_core.rs`, `build.rs`):

1. `build.rs` embeds `stdlib/*.swift` in `rustyswiftc` (`core_sources.rs`) and bakes in
   `RUSTYSWIFT_CORE_KEY`. That is an FNV hash of the runtime's sources, `rustc -vV`, `stdlib/`,
   `rustyswiftc/src` and `rustyswift-syntax/src`. Any change that can change the compiled core
   changes the key. `build.rs` now reruns on compiler edits, to compute the key, so it skips
   recompiling the runtime when the runtime's sources are unchanged (`librustyswift_rt.stamp`).
2. When `rustyswiftc` compiles a program, it looks for
   `<runtime dir>/core-<key>/librustyswift_core.rlib`, and then for the same path under
   `~/.cache/rustyswift/` (`$XDG_CACHE_HOME`, `%LOCALAPPDATA%`). If neither exists, it runs itself
   in core mode:
   `rustyswiftc --rustyswift-core src/*.swift --crate-type rlib --crate-name rustyswift_core -C opt-level=2`.
   The output goes to a private directory, which is renamed into place when it is complete, so
   concurrent compilers never see half a core. If two compilers race, the second one's rename
   fails, and it uses the first one's core. Cores of earlier keys are deleted.
   `--remap-path-prefix` records the final path, so diagnostics and go-to-definition point at
   `core-<key>/src/*.swift`.
   This was tested with 16 compilers starting at once on a missing core, three times. All 16
   compiled and ran correctly, each round left one core, and no temporary directory remained.
   `rustyswift build` with `RUSTYSWIFT_JOBS=8` was also tested on the `Layers` and `UnitsApp`
   packages, starting without a core: the first parallel jobs built it.
   Package builds list `rustyswiftc` itself among each step's inputs, and the key only changes
   when the compiler is rebuilt. A library compiled against an older core is therefore rebuilt
   before it could meet the new one.
3. The core is built like the runtime: `-C opt-level=2`, overflow checks on, edition 2024.
4. `rustyswiftc --build-core` builds it if needed and prints its path. `scripts/install.sh` runs
   this once, so an install (and the release tarball) ships it next to `librustyswift_rt.rlib`.
   `RUSTYSWIFT_CORE_DIR` names a prebuilt core instead.

### 1.3 Binding to the compiler

The runtime and the compiler agree on Rust names: label mangling (`partition(by:)` is
`partition__by`), `METHOD_RENAMES` (`min` is `ts_min`) and `FREE_ARITY_RENAMES` (`min/3` is
`ts_min_3`). The core keeps that contract, so nothing changes at call sites:

- **Label mangling and method renames** apply to the core's declarations as to any program's.
- **Arity overloads** get the name the call lowering expects from `@_silgen_name("ts_min_3")`,
  as Swift's standard library binds declarations to fixed symbols. This is accepted only in core
  mode, and is an error anywhere else. Without it, the overload pass would hash-mangle
  `min(_:_:_:)` to `min_ts9e3afcb9`.
- **Extension traits.** In core mode, an extension trait with public members is `pub` and named
  `__CoreExt_…`. The program's glob import then brings it into scope, and the program's own
  `__Ext_…` traits cannot shadow it.
- **Shadowing.** In core mode, `extension Array` is implemented for `[Element]`, one autoderef
  step past `Vec`. A program's own `extension Array { mutating func partition(by:) }` is on `Vec`,
  so Rust's method probe finds it first, and it wins as in Swift. Without this rule, that
  program failed with E0034 (multiple applicable items). The rule also gives the members to
  mutable slices, as the Rust version did.
- **`@inlinable`** is `#[inline]`, as for every RustySwift function, so non-generic functions
  inline across the crate boundary as the runtime's do.
- The compiler's knowledge of these names stays in its tables (return types in `tyenv.rs`,
  `SWIFT_FREE_FUNCTIONS`, `CORE_FUNCTIONS`). A file that imports a std module pins the core's free
  functions to `::rustyswift_core::<name>` (`CORE_LIBRARY_FUNCTIONS` in `lower/item.rs`), as it
  pins the runtime's. The core also writes an interface (`librustyswift_core.rustyswiftmodule`),
  which the compiler reads (§2.2).

## 2. The pilot

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `min(_:_:)`, `max(_:_:)`, `min`/`max` with 3 and 4 arguments | `Algorithm.swift` (47 lines) | `functions.rs`: `min`, `max`, `ts_min_3`, `ts_min_4`, `ts_max_3`, `ts_max_4` |
| `sqrt`, `pow`, `floor`, `ceil` | `Math.swift` (26 lines) | `functions.rs`: the four Foundation functions |
| `Array.partition(by:)` (Swift's two-ended algorithm) | `Partition.swift` (36 lines) | `array.rs`: `SwiftMutableCollection::partition__by` |

The pilot covers both kinds of runtime API: free functions (including generic ones and arity
overloads) and methods on a standard type (a `mutating` method with a closure parameter). The
Sequence/Collection algorithms and the Set algebra that the brief named were tried first. They
are blocked by missing features, which section 5 lists with the evidence. Each blocker is a
finding of this pilot.

New tests: `tests/run/stdlib_core_functions.swift` covers ties (`min` returns the first of
equal values, `max` the last), Strings, `Swift.min` and the arities. `tests/run/stdlib_core_partition.swift`
checks Swift's element order afterwards, plus empty, all-in and none-in arrays, structs and
Strings. `tests/bench/stdlibcore.swift` (and its Rust baseline) runs the moved functions in hot
loops. The Rust unit tests of the moved functions were removed from `crates/rustyswift-rt/tests`.

### 2.1 Second step: the free functions (`functions.rs`)

Once the features of section 5 had landed, the next module in §4.2's order moved: the free
functions that `functions.rs` still held.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `fatalError(_:)`, `fatalError()`, `precondition(_:_:)`, `precondition(_:)`, `assert(_:_:)`, `assert(_:)` | `Assert.swift` (77 lines) | `functions.rs`: `fatalError`, `ts_fatalError_0`, `precondition`, `ts_precondition_1`, `assert`, `ts_assert_1` |
| `stride(from:to:by:)`, `stride(from:through:by:)` | `Stride.swift` (48 lines) | `functions.rs`: `stride__from_to_by`, `stride__from_through_by` and their helper |
| `readLine()` | `InputStream.swift` (18 lines) | `functions.rs`: `readLine` |

`functions.rs` went from 132 to 32 lines. It keeps `_trap` (§5.7), `abs` and `zip`, plus
`_isDebugAssertConfiguration()` (`cfg!(debug_assertions)`, which RustySwift cannot spell) and
the `CommandLine.arguments` hook. `abs` and `zip` stay in Rust on purpose:

- `abs` is `SwiftAbs`, which also covers references and unsigned integers and must give `+0.0`
  for `-0.0`. A core `abs<T: SignedNumeric & Comparable>` would lose the first two.
- `zip(borrow a, borrow b)` needs the call-site wrap of §5.2, which a core callee does not get
  until the compiler reads the core's interface (step 7). *Done:* `zip` moved in §2.2.

How each is written:

- **Traps.** `fatalError` is `_trap("Fatal error: \(message)")`, with `@track_caller`, so the trap
  is reported at the program's call as before. `precondition` and `assert` are `@inlinable`
  checks whose failing path is a `@cold`, `@inline(never)`, `@track_caller` helper
  (`_preconditionFailure`, `_assertionFailure`) that formats the message. `assert` checks only
  under `_isDebugAssertConfiguration()`, as the runtime's version did. The runtime is built
  optimized, so `assert` does not fire in programs, before or after this change. (§2.3 makes
  `assert` follow the program's build.)
- **`stride`** is generic over `T: AdditiveArithmetic & Comparable` (§5.3) and returns `[T]`, as
  the runtime's version did. (It is now over `Strideable`, §2.17.) A zero stride traps with
  Swift's message. Each step is the runtime's
  `_strideStep` (Swift's `Strideable._step`): an integer stride ends where the next value would
  overflow (`stride(from: Int8(125), through: .max, by: 1)` is 125, 126, 127), and a
  floating-point stride is `start + n * stride`, fused like Swift's `addingProduct`, so rounding
  errors do not accumulate (`tests/run/stdlib_core_stride_bounds.swift`).
- **`readLine`** calls `std.io.stdin().read_line(&line)` through `try?`. `"\r\n"` is one
  `Character`, so a single `removeLast()` drops either line terminator.

The compiler change is one table: `CORE_LIBRARY_FUNCTIONS` now names `assert`, `fatalError`,
`precondition` and `readLine`, so a file that imports a std module pins them to the core.

**Generated code.** The comparison builds the same program with `origin/main`'s compiler and
with this one, at `--release`, each function `@inline(never)`:

- `stride(from:to:by:)` over `Int` and `stride(from:through:by:)` over `Double`, in `for` loops:
  identical assembly (121 and 115 instructions), apart from addresses.
- `fatalError("…\(i)")` behind a branch: identical.
- A loop with `precondition(x < n, "out of range")`: 67 instructions against 80. The check is
  inlined in both. The failing path is now a call to the out-of-line helper, where the runtime's
  generic `precondition<M: Display>` inlined a `panic!` with its formatting. The loop body is
  24 instructions against 23 (one more register move). In both, the message `String` is built
  on every iteration, because the call lowering evaluates the argument eagerly (Swift's is an
  autoclosure). That is unchanged and is a lowering issue, not a core one. (§2.3 fixes it.)
- Benchmark binaries: 7 of 12 are within 16 bytes of `.text` (a different code layout in the
  runtime crate). `actors` is 688 bytes larger, from the runtime's executor being split
  differently into codegen units, not from moved code. `stdlibcore` is 864 bytes larger: its new
  `strides` section uses the moved functions.

**Benchmarks.** `tests/bench/stdlibcore.swift` (and its Rust baseline) gained a `strides` section:
`stride` up and down with a `precondition` in the loop, and a `Double` stride. Each benchmark was
built once with each compiler and run 9 rounds, interleaved (base, new, then new, base). Times
are the best of 9, in seconds:

| benchmark | base | new | new/base |
|---|---|---|---|
| actors | 0.186 | 0.187 | 1.00 |
| binarytrees | 1.479 | 1.610 | 1.09 (rerun of 7 rounds: 1.494 base, 1.463 new) |
| fannkuch | 1.946 | 1.967 | 1.01 |
| graph | 0.825 | 0.717 | 0.87 |
| interpolation | 0.189 | 0.186 | 0.98 |
| nbody | 0.735 | 0.733 | 1.00 |
| parser | 0.182 | 0.181 | 1.00 |
| seqext | 0.039 | 0.039 | 0.99 |
| sorting | 0.497 | 0.490 | 0.99 |
| spectralnorm | 0.386 | 0.382 | 0.99 |
| stdlibcore | 0.553 | 0.551 | 1.00 |
| wordfreq | 0.390 | 0.397 | 1.02 |

All outputs are equal to each other and to the Rust baselines. `binarytrees` and `graph` do not
call any moved function and their machine code is unchanged apart from addresses, so their swings
are noise; an earlier full run had them at 1.01 and 0.95.

**Tests.** `tests/run/stdlib_core_assert_stride.swift` (with a `.in` file for `readLine`,
including a `\r\n` line, an empty line and a last line without a terminator),
`stdlib_core_precondition_trap.swift` and `stdlib_core_stride_zero.swift` (the traps and their
messages). The Rust unit tests of the moved functions were removed from
`crates/rustyswift-rt/tests/api.rs`.

### 2.2 The compiler reads the core's interface; `zip`

Step 7 of §6, for free functions. When the compiler links a program with the core, it also
parses the core's interface (`librustyswift_core.rustyswiftmodule`, next to the rlib), applies
its `@_silgen_name`s and indexes its public free functions (`Index::core_funcs`). A free call
that no declaration of the program matches (and that no `import`ed Rust item names) is resolved
against them, by label, as a call of the program's own function. The program's own `zip`, or
a function-typed local of that name, still wins.

The arguments of such a call are lowered as a runtime function's were (`foreign_args`), so the
generated code of existing calls does not change, unless the core's declaration changes how an
argument is passed. So far that is one case: a `borrow xs` argument for a sequence parameter is
`ts_borrowed_seq(&xs)` (§5.2), read in place, its elements copied one at a time. The call
also gets the declaration's `throws`, `rethrows` and `async`. The core's extension members
(`partition(by:)`) are not read yet. No core member has a `Self` parameter yet, so a literal
argument of one (§5.3) waits for the first that does (the numeric members, step 3).

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `zip(_:_:)` | `Zip.swift` (11 lines) | `functions.rs`: `zip` |

`zip` is `std.iter.zip(sequence1, sequence2).collect()` over two `Sequence` parameters, which
is what the runtime's `a.into_iter().zip(b).collect()` was. `zip(borrow a, borrow b)` now gives
pairs of values, as Swift's does, where the runtime's gave pairs of references.
`CORE_LIBRARY_FUNCTIONS` names it, so a file that imports a std module pins `zip` to the core
rather than to `std::iter::zip`.

**Generated code.** `@inline(never)` functions returning `zip(a, b)` of `[Int]` and `[String]`, and
summing `x * y` over `zip(a, b)` of two `[Int]`, at `-C opt-level=3`: the program's lowered AST is
identical. The first function is 273 instructions against 274. The second is 246 against 240:
the same calls and the same loop, with different register allocation (the zip instance comes
from the core's MIR instead of the runtime's). No benchmark calls `zip`.

**Tests.** `tests/run/stdlib_core_zip.swift`: arrays, `borrow` arguments (the arrays stay
usable and the pairs hold values), unbounded ranges, Strings, `indices`, `stride` and
`dropFirst()`. Its output equals swiftc's for the same program without `borrow`.

### 2.3 `@autoclosure`, and `assert` in the program's build

The checks of `Assert.swift` now take their conditions and messages as `@autoclosure`s, as Swift's
do, and `assert` follows the build of the program instead of the runtime's.

- **`@autoclosure`** is a parameter attribute, for programs as for the core. A call wraps the
  argument (or the default value) in a closure, `{ e }`, and lowers it as a closure argument of
  the function type `() -> T`. A plain variable or property argument is `copy`'d inside the
  closure, so it is not moved into it (`fatalError(why)`). A call of a core function with an
  `@autoclosure` parameter is resolved through the core's interface (§2.2). That is why this
  needed step 7 first.
- **One declaration per check.** `fatalError`, `precondition` and `assert` have a default
  message (`String()`), so `ts_fatalError_0`, `ts_precondition_1` and `ts_assert_1` (and their
  `FREE_ARITY_RENAMES`) are gone. An empty message prints the prefix alone (`Fatal error`), as in
  Swift. `preconditionFailure` and `assertionFailure` are new.
- **`assert` follows the program.** `_isDebugAssertConfiguration()` is rustc's
  `core::intrinsics::ub_checks()`. That follows `-C debug-assertions` (on at opt-level 0, off
  with `-O`), and it is evaluated where a generic or `#[inline]` caller is instantiated: the
  program, which inlines the core's `@inlinable` `assert`. The runtime and the core are built
  with `#![rustc_preserve_ub_checks]`, so their own optimized builds do not fold it away. In a
  debug build, `assert` and `assertionFailure` are checked. With `-O` (`rustyswift build
  --release`), they are removed, and neither their conditions nor their messages are evaluated.
  `precondition`, `preconditionFailure` and `fatalError` are checked in every build and keep
  their messages, which Swift drops under `-O`.

**Generated code** (`-C opt-level=3`, `@inline(never)` functions, instructions, base → new):

| function | debug assertions on | off |
|---|---|---|
| a loop with `precondition(i < xs.count, "index \(i) out of range")` | 204 → 81 | 151 → 66 |
| `precondition(x > 0)` then `assert(x < 100, "too big: \(x)")` | 146 → 95 | 100 → 27 |
| `if x < 0 { fatalError("negative \(x)") }` | 54 → 9 | 53 → 9 |

The message is built only on the failing path, inside the closure, which is no longer inlined
into the caller's hot path. In the base, the message `String` was built on every iteration.

**Benchmarks** (best of 9, interleaved): `stdlibcore`, whose `strides` section has a
`precondition` with an interpolated message in its loop, goes from 0.571 s to 0.513 s (0.90).
The other eleven are within noise (0.93 to 1.03), with `.text` within 64 bytes, except
`stdlibcore`'s (240 bytes larger).

**Tests.** `tests/run/autoclosure.swift` covers program-declared `@autoclosure` parameters
(lazy, repeated and generic, a default value, a method). Its output equals swiftc's.
`stdlib_core_assert_lazy.swift` checks that a message is not built when its check holds, and
that `assert` fires in a debug build. `stdlib_core_assert_release.swift` (`-O`) checks that
`assert` and `assertionFailure` are removed. `stdlib_core_assertion_failure.swift` and
`stdlib_core_precondition_failure.swift` cover the two new functions.

### 2.4 Suppressed conformances on generic parameters; `swap`

§5.6. A generic parameter is implicitly `Clone + 'static` (`ty.rs`, `generics`). Swift's
spelling for dropping an implicit constraint is a suppressed conformance, which the parser
already read (`TypeKind::Suppressed`). Now `T: ~Copyable` drops the `Clone` bound and
`T: ~Escapable` drops the `'static`, in the core and in programs. A program's
`func exchange<T: ~Copyable>(_ a: inout T, _ b: inout T)` now takes a `~Copyable` struct, where
the implicit `Clone` used to reject it.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `swap(_:_:)` | `Swap.swift` (10 lines) | `lazy.rs`: `swap` |

`swap<T: ~Copyable & ~Escapable>(_ a: inout T, _ b: inout T)` is `std.mem.swap(&a, &b)`, with
the same bounds as the runtime's `swap<T>` (none). `CORE_LIBRARY_FUNCTIONS` now names it, so a
file that imports a std module pins `swap` to the core, not to `std::mem::swap`.

**Generated code.** Calls of `swap` lower to the same `swap(&mut a, &mut b)` as before. The
callee is `std::mem::swap` in both. `@inline(never)` functions swapping two `Int` locals in a
loop and two `inout String`s, at `-C opt-level=3`, are 35 and 9 instructions, before and after.
No benchmark calls `swap`, and every benchmark binary's `.text` is the same size as on `main`.

**Tests.** `tests/run/stdlib_core_swap.swift` swaps Ints, Strings, arrays, class references and,
through a program's `exchange<T: ~Copyable>`, a `~Copyable` struct. Its output equals swiftc's.

### 2.5 Third step: numeric members (`numeric.rs`)

Step 3 of §6, for the members that need nothing but the protocols' operators. They are
`extension BinaryInteger` and `extension FloatingPoint` in the core: extension traits over the
runtime's protocol traits (§5.3), so every integer or floating-point type has them, and a
generic `T: BinaryInteger` does too.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `isMultiple(of:)`, `quotientAndRemainder(dividingBy:)` | `Integers.swift` | `numeric.rs`: `SwiftInteger` |
| `isNaN`, `isZero`, `advanced(by:)`, `distance(to:)` | `FloatingPoint.swift` | `numeric.rs`: `SwiftFloatingPoint` |

`isMultiple(of:)` is `self % other == 0`, after the two cases where `%` cannot be used: a zero
`other` (only zero is a multiple of zero) and -1 (`Int.min % -1` overflows; every value is a
multiple of -1). -1 is tested as `other < 0 && other + 1 == 0`, which an unsigned type also
accepts. `quotientAndRemainder(dividingBy:)` is `@track_caller`, so a division by zero is
reported at the program's call, as before. `isNaN` is `self != self`, which is what Rust's
`is_nan` is. The integer `advanced(by:)` and `distance(to:)` stay: they take and return an
`Int` whatever the receiver's width, which needs `numericCast` (§5.3). So do the members that
need a type's own operations (`magnitude`, the bit counts, `Int.max`, `squareRoot()`,
`rounded()`, `isFinite`, the constants).

A literal of a generic numeric type is `ts_int_literal::<T>(…)`. Its implementations were not
`#[inline]`, so in an optimized program each literal in generic code was a call into the
runtime that rustc could not fold. They are now `#[inline]`. This applies to every generic
numeric function, the program's as well as the core's.

**Generated code.** `@inline(never)` functions at `-C opt-level=3`, with a divisor read at run
time: counting the multiples of `k` in an `[Int]` is 54 instructions against 59 (the `-1` test
is hoisted out of the loop, where `wrapping_rem` tested it on each element); summing digits with
`quotientAndRemainder(dividingBy: 10)`, counting `isNaN || isZero` in a `[Double]`, and
`advanced(by:)` plus `distance(to:)` are identical. With a constant divisor, the first is
identical too.

**Tests.** `tests/run/stdlib_core_numeric.swift`: signed and unsigned receivers, `Int.min` and
`Int8.min` by -1, zero divisors, generic `T: BinaryInteger` and `T: FloatingPoint` callers,
NaN, negative zero and `Float`. Its output equals swiftc's.

### 2.6 Generic integer conversions (`numericCast`); the bit counts and integer strides

§5.3's `numericCast`. A conversion `U(x)` between two integer types, where `U` or `x`'s type is a
generic integer parameter (or `Self` in `extension BinaryInteger`), now lowers to
`::rustyswift_rt::ts_int_convert::<U, _>(x)`. That is `U(exactly: x)`, or a trap with Swift's
message (`Not enough bits to represent the passed value`, or `Negative value is not
representable` for a negative value into an unsigned type). The runtime's `BinaryInteger` now
has the conversions from any integer as supertraits (`SwiftIntegerInit`, `ExactSource`,
`TruncSource`), so `T(exactly:)`, `T(truncatingIfNeeded:)` and `T(clamping:)` work on a generic
`T`, and so do the `ReportingOverflow` operations (`SwiftWrapping`). The conversion between two
concrete types is unchanged (`ts_convert`), and so is `T(n)` from an `Int`, which the protocol's
`ConvertFrom<i64>` covers. `Int8(exactly: x)` and `Int(_:radix:)` are now typed as optionals, so
`return Int8(exactly: x)` from a function returning `Int8?` is no longer wrapped twice.

Rust's compiler intrinsics are the core's `Builtin`. The core is compiled with
`#![feature(core_intrinsics)]`, and `std.intrinsics.ctpop(self)` is generic over the integer
types, as Swift's `Builtin.int_ctpop` is. `std`, `core` and `alloc` in an extension of a
standard type are now the crates, not implicit members of `self`.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `numericCast(_:)` | `Integers.swift` | (new) |
| `nonzeroBitCount`, `leadingZeroBitCount` (`extension FixedWidthInteger`, as in Swift), `trailingZeroBitCount` | `Integers.swift` | `numeric.rs`: `SwiftInteger` |
| the integer `advanced(by:)`, `distance(to:)` | `Integers.swift` | `numeric.rs`: `SwiftInteger` |

`advanced(by:)` of a type narrower than `Int` is `Self(Int(self) &+ n)`: when the sum wraps in
`Int`, the wrapped value is outside the narrower type's range too, so the conversion traps as
the true sum would. For a 64-bit type it is `addingReportingOverflow` (or
`subtractingReportingOverflow` by `n.magnitude` for an unsigned type and a negative `n`).
`distance(to:)` is `Int(other) &- Int(self)` for a narrower type, which cannot overflow, and a
checked subtraction otherwise. The traps have Swift's messages: `Not enough bits to represent
the passed value` and `Distance is not representable in Int`, from `@cold`, `@inline(never)`
helpers. The runtime's versions computed in `i128` and trapped with `arithmetic overflow`.
`UInt64(1 << 63).distance(to: 0)` is now `Int.min`, where Swift traps.

What stays in the runtime are the per-type members, as Swift generates them per type:
`magnitude` (with its `Magnitude` type), `Self.max`, `Self.min`, `Self.bitWidth`, the
floating-point constants and `sign` (and, until §2.7, `squareRoot()`, `rounded()`, `isFinite`
and `isInfinite`). The core cannot write them generically: Rust's floating-point intrinsics are bounded by a private
trait, and the core cannot implement the runtime's traits for the primitive types (the orphan
rule). §5.3 records what moving them needs.

**Generated code** (`@inline(never)` functions at `-C opt-level=3`, inputs read at run time;
instructions, base → new). In the base, each member was a call into the runtime's out-of-line
function (12 to 20 more instructions per call). In the new build every one is inlined:

| function | base (+ callee) | new |
|---|---|---|
| sum of the three bit counts over `[Int]` | 54 | 54 (identical) |
| `nonzeroBitCount + trailingZeroBitCount` over `[UInt8]` | 30 | 30 (identical) |
| generic `nonzeroBitCount` on `UInt16`, `Int` | 18, 20 | 18, 20 (identical) |
| `x.advanced(by: n)` summed over `[Int]` | 37 (+18) | 38, no call (`add`, `jo`) |
| the same over `[Int8]` | 36 (+19) | 63, no call (unrolled) |
| the same over `[UInt]` | 37 (+12) | 106, no call (unswitched on the sign of `n`, unrolled 4×: 3 instructions per element) |
| `a.advanced(by: b)` on `Int` | 7 (+18) | 7 |
| `distance(to:)` between neighbours of an `[Int]` | 43 (+19) | 26 |
| `distance(to:)` on `Int16`, `UInt64` | 7 (+4), 7 (+15) | 4, 19 |

**Tests.** `tests/run/stdlib_core_numeric.swift` gained the bit counts (zero, negative values,
generic `T: FixedWidthInteger`), `advanced(by:)` and `distance(to:)` at the ends of the signed
and unsigned ranges, `numericCast` both ways and generic `Int(x)`, `T(exactly:)`. Its output
equals swiftc's. `stdlib_core_advanced_trap.swift`, `stdlib_core_distance_trap.swift` and
`stdlib_core_numeric_cast_trap.swift` check the traps and their messages.

### 2.7 The floating-point protocol extension (`FloatingPoint.swift`)

Swift's `FloatingPoint.swift` is a protocol extension written with the per-type requirements:
`squareRoot()` is `formSquareRoot()` on a copy, `rounded(_:)` is `round(_:)` on a copy, and
`truncatingRemainder(dividingBy:)` is `formTruncatingRemainder(dividingBy:)` on a copy. The core
now has that split. The runtime's `SwiftFloatingPoint` keeps the per-type requirements, which
gain Swift's own names (`formSquareRoot()` and `formTruncatingRemainder(dividingBy:)` are new
API for programs too). `SwiftRounding` keeps only `round(_:)` (`ts_round_1`), and is now a
supertrait of `FloatingPoint`, so the core's generic code reaches it.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `squareRoot()`, `truncatingRemainder(dividingBy:)` | `FloatingPoint.swift` | `numeric.rs`: `SwiftFloatingPoint` |
| `rounded()`, `rounded(_:)`, `round()` | `FloatingPoint.swift` | `numeric.rs`: `SwiftRounding` |
| `isFinite` (`magnitude < .infinity`), `isInfinite` (`magnitude == .infinity`) | `FloatingPoint.swift` | `numeric.rs`: `SwiftFloatingPoint` |

`rounded(_:)` and `round()` are arity overloads that the call lowering names `ts_rounded_1` and
`ts_round` (`ARITY_RENAMES`). `@_silgen_name` now also applies to the methods of the core's
extensions, so `@_silgen_name("ts_rounded_1") public func rounded(_ rule:)` gets that name, as
the arity overloads of `min` and `max` do (§1.3). `isFinite` is what Rust's `f64::is_finite` is:
`self.abs() < INFINITY`.

**Generated code.** `@inline(never)` functions at `-C opt-level=3`, with inputs read at run time.
Each one sums or counts over a `[Double]` (`[Float]` for `isInfinite`): `squareRoot()`,
`rounded()`, `rounded(.down)`, `round(.up)` then `rounded(.toNearestOrEven)`,
`truncatingRemainder(dividingBy:)`, `isFinite`, `isInfinite`, the mutating `round()`, and a
generic `T: FloatingPoint` `squareRoot()`. All nine are identical to `main`'s, instruction for
instruction (76, 26, 26, 79, 89, 60, 7, 89, 4).

**Tests.** `tests/run/stdlib_core_float.swift`: the members on `Double` and `Float`, generic
callers, every rounding rule, negative remainders, NaN and the infinities, and the new
`formSquareRoot()` and `formTruncatingRemainder(dividingBy:)`. Its output equals swiftc's. The
runtime's unit tests now exercise the remaining requirements.

### 2.8 Borrowed iteration of sequence parameters; the `Set` algebra (`Set.swift`)

Step 6 of §6 (#482). A sequence parameter `S: Sequence where S.Element == X` is seen through
`SeqOf` (§5.2), which yields owned `X`s: a `borrow xs` argument's elements were each copied as
they were read. In core code that only looks at most of them (a set operation checks `contains`
first) that was one `String` allocation per element read, where the runtime's
`S::Item: Borrow<T>` version copied only what it kept. Moving the `Set` algebra was blocked on
it: `a.union(borrow b)` of `Set<String>` went from 283 to 476 instructions.

**Borrowed iteration.** RustySwift already spells "read the elements in place": `for x in borrow
s`, whose `x` is a borrow, copied where it is moved. It now also covers the two cases it could
not:

- **A sequence parameter** (`SeqOf`): the loop takes the parameter's own items, `X`s or `&X`s,
  and binds `x` to each one read in place,
  `for __it in SeqOf::ts_items(s) { let x = ElementOf::<X>::ts_element(&__it); … }`.
  `ElementOf` (the `X`-or-`&X` trait of §5.2) gains `ts_element(&self) -> &X`. A `borrow xs`
  argument's elements are therefore never copied as they are read; an owned argument's are
  moved into the loop and read in place too. A parameter used again after the loop is copied
  for it, as `for x in s` copies it (the liveness analysis treats the loop as a move of a
  generic parameter).
- **A Set or an Array of a generic element** (`for e in borrow self` in `extension Set`): the
  `Unref` rebinding that gives a `Copyable` element by value cannot apply to a generic `Element`,
  so `e` was a `&Element` that every use copied.

  In both cases each bound name is now a borrow used as `(*x)`, as a `borrowing` parameter is,
  so a use that only reads it (a comparison, a member, `contains`) does not copy it.
- `s.contains(x)` and `s.remove(x)` on a Set (`contains` on an Array) lend such a borrowed `x`
  (`ts_contains(&(*x))`) rather than copy it: the runtime takes any `Borrow` of the element.
  That applies to `borrowing` parameters of programs too (`func f(_ x: borrowing String)
  { s.contains(x) }`).
- `s.insert(x)` on a Set as a statement, whose `(inserted, memberAfterInsert)` result is not
  used, is `ts_insert_discarded(x)` (`HashSet::insert`). `ts_insert` looked the element up, then
  inserted a copy of it to return the original. This applies to every program.
- `Set(s)` of a sequence parameter is `ts_sequence_set(s)`, which moves the elements `s` owns.

Swift's SE-0377 `borrowing` is a parameter modifier; issue #482 also floated a `for borrowing x`
spelling. The existing `for x in borrow s` already means "the elements, in place", so the
feature extends it rather than adding syntax.

| Moved | RustySwift (`stdlib/`) | Removed from `rustyswift-rt` |
|---|---|---|
| `union(_:)`, `intersection(_:)`, `subtracting(_:)`, `symmetricDifference(_:)` | `Set.swift` | `set.rs`: `SwiftSet` |
| `formUnion(_:)`, `formIntersection(_:)`, `subtract(_:)`, `formSymmetricDifference(_:)` | `Set.swift` | `set.rs`: `SwiftSet` |
| `isSubset(of:)`, `isStrictSubset(of:)`, `isSuperset(of:)`, `isStrictSuperset(of:)`, `isDisjoint(with:)` | `Set.swift` | `set.rs`: `SwiftSet`, `collect_set` |

Each is `extension Set` with `<S: Sequence>(_ other: S) where S.Element == Element`, as in
Swift. `union` and `intersection` keep the call lowering's names (`ts_union`,
`ts_intersection`) through `@_silgen_name`. `formUnion` is
`for e in borrow other { if !contains(e) { insert(e) } }`: an element is copied only when it is
inserted. `formIntersection` is `retain` over `Set(other)`. The operations that return a new set
repeat their mutating twin's loop instead of calling it: a sequence parameter passed on to another
sequence parameter is a `SeqOf`, a sequence of copies.

**Generated code** (`-C opt-level=3`, 20 `@inline(never)` functions, inputs read at run time).
"Own" is the function's instructions, "with callees" adds every function it calls, transitively,
that is compiled into the program (the set operations' instances and `hashbrown`'s), each once.
"Executed" is the instructions run by the call, counted by callgrind over sets of 3,000 elements,
new / base:

| function | own | with callees | executed (n = 3000) |
|---|---|---|---|
| `a.union(borrow b)`, `Set<Int>` | 107 → 107 | 1056 → 1056 | 0.998 |
| `a.union(xs)`, `[Int]` | 95 → 163 | 1146 → 1112 | 1.000 |
| `a.intersection(borrow b)`, `Set<Int>` | 165 → 195 | 1278 → 1308 | 1.005 |
| `a.subtracting(borrow xs)`, `[Int]` | 115 → 111 | 431 → 427 | 0.995 |
| `a.symmetricDifference(borrow b)`, `Set<Int>` | 172 → 180 | 1373 → 1381 | 1.000 |
| `a.formUnion(xs)`, `[Int]` | 67 → 132 | 1018 → 981 | 1.000 |
| `a.formIntersection(borrow b)`, `Set<Int>` | 207 → 207 | 1224 → 1224 | 1.001 |
| `a.subtract(xs)`, `[Int]` | 159 → 159 | 387 → 387 | 1.000 |
| `a.formSymmetricDifference(borrow xs)`, `[Int]` | 195 → 167 | 1056 → 1095 | 0.998 |
| `a.isSubset(of: borrow b)`, `Set<Int>` | 115 → 126 | 1132 → 1143 | 1.000 |
| `a.isSuperset(of: borrow xs)`, `[Int]` | 78 → 78 | 306 → 306 | 1.000 |
| `a.isDisjoint(with: n...(n + 100))` | 132 → 92 | 360 → 320 | 1.024 |
| `a.isStrictSuperset(of: borrow b)`, `Set<Int>` | 120 → 132 | 1137 → 1149 | 1.000 |
| `a.union(borrow b)`, `Set<String>` | 136 → 136 | 1410 → 1410 | 0.999 |
| `a.formUnion(borrow ws)`, `[String]` | 95 → 95 | 1023 → 1023 | 0.999 |
| `a.intersection(borrow b)`, `Set<String>` | 230 → 250 | 1322 → 1342 | 1.000 |
| `a.subtract(borrow b)`, `Set<String>` | 166 → 166 | 400 → 400 | 0.999 |
| `a.isSuperset(of: borrow b)`, `Set<String>` | 123 → 123 | 357 → 357 | 0.429 |
| `a.isDisjoint(with: borrow ws)`, `[String]` | 94 → 94 | 328 → 328 | 1.000 |
| `a.isSubset(of: borrow b)`, `Set<String>` | 174 → 186 | 1266 → 1278 | 1.000 |
| total | 2745 → 2899 | 18010 → 18027 | |

The program's lowered code is identical; only the callees changed. Every `Set<String>` operation
with a `borrow` argument that the runtime wrote as a loop (`union`, `formUnion`, `subtract`,
`isSuperset`, `isDisjoint`) is identical to `main` with its callees: no element is copied as it
is read. The executed counts are within 0.5% of `main`'s everywhere but two calls that stop
early: `isSuperset(of:)` of Strings, whose count depends on the hash seed, and
`isDisjoint(with: n...m)`, 2.4% more, because Rust's `for` over a closed range steps less
efficiently than the `all` (`RangeInclusive::try_fold`) the runtime used.

Statically, a program's function is larger where the runtime's out-of-line instance is now
inlined into it (`union` and `formUnion` of an Array: 95 → 163 and 67 → 132 own, but 1,146 →
1,112 and 1,018 → 981 with callees). With callees, the six operations that build `Set(other)`
first are 8 to 39 instructions larger (at most 3.7%, `formSymmetricDifference`): `Set(other)` is
`HashSet::from_iter`, instantiated with the parameter's iterator set up in the caller, where the
runtime's `collect_set` was a single call. The run time of those calls is unchanged (the
"executed" column). Over the twenty functions the total with callees is 18,010 → 18,027 (+0.1%).

A first version iterated `SeqOf` with `next()` only, and the sets it collected took up to 47%
more instructions to build (`HashSet::from_iter` drives its source with `fold`, which a
`HashSet`'s iterator implements group by group). `SeqOfIter` now forwards `fold` to the inner
iterator, which helps every `Array(s)`, `Set(s)` and `for_each` over a sequence parameter.

**Benchmarks.** `tests/bench/stdlibcore.swift` (and its Rust baseline) gained a `sets` section:
`union`, `intersection`, `symmetricDifference`, `subtracting`, `formUnion`, `subtract`,
`isSubset`, `isSuperset` and `isDisjoint` over `Set<Int>` and `Set<String>` with `borrow`
arguments. Best of 9 rounds, interleaved (base, new, then new, base), in seconds:

| benchmark | base | new | new/base |
|---|---|---|---|
| actors | 0.186 | 0.187 | 1.00 |
| binarytrees | 1.483 | 1.371 | 0.92 (rerun: 1.433, 1.383, 0.96) |
| fannkuch | 1.925 | 1.940 | 1.01 |
| graph | 0.758 | 0.759 | 1.00 |
| interpolation | 0.183 | 0.182 | 0.99 |
| nbody | 0.734 | 0.733 | 1.00 |
| parser | 0.182 | 0.183 | 1.00 |
| seqext | 0.040 | 0.041 | 1.02 (rerun: 0.99) |
| sorting | 0.450 | 0.449 | 1.00 |
| spectralnorm | 0.384 | 0.384 | 1.00 |
| stdlibcore | 0.901 | 0.852 | 0.95 (rerun: 0.851, 0.848, 1.00) |
| wordfreq | 0.401 | 0.398 | 0.99 |

All outputs are equal to each other and to the Rust baselines. `binarytrees` calls nothing that
changed. The machine is shared, so wall times swing by up to 10% between runs (`graph` measured
1.06 to 1.16 in earlier runs, bimodally in the base). Instructions executed, by callgrind, are
the steadier figure: `stdlibcore` runs 8,564M → 8,427M (−1.6%, its `sets` section), and `graph`,
whose only change is `visited.insert(x)` as a statement (`ts_insert_discarded`), 1,631M → 1,621M
(−0.6%).

**Tests.** `tests/run/stdlib_core_set.swift`: all thirteen operations with Arrays, Sets, ranges,
literals and `borrow` arguments, over Ints and Strings, with duplicates, empty sets, and generic
callers. `tests/run/borrowed_sequence_loops.swift`: `for x in borrow s` over sequence parameters
(owned, borrowed, a Set; with `where`, labeled `break`/`continue`, tuple patterns, a parameter
used again afterwards) and over `self` in `extension Set` and `extension Array`, plus a discarded
`insert`. Both outputs equal swiftc's for the same programs without `borrow`. The runtime's
`set_algebra` unit test was removed.

### 2.9 One element source for the runtime's sequence algorithms (#470, stage 1)

The first stage of §5.4: the runtime's receiver traits share one element source, with no change
to what programs compile to. Before, five traits each declared `type Element` and `ts_elems()`
and expanded `seq_core!` (`SwiftSequence` for `[T]`, `SwiftIteratorSequence` for every cloneable
iterator, `SwiftSetSequence`, `SwiftDictionarySequence`, and `SwiftString` for `str`), and two of
them also expanded `seq_search!` and `seq_array_like!`. One trait cannot be implemented directly
for all of those receivers: a blanket impl over `I: Iterator + Clone` beside an impl for `HashSet`
or `str` is refused by coherence, since std could make either an iterator.

**Design.** The trait takes the receiver's kind as a type parameter:

```rust
pub trait SwiftElements<K> {
    type Element;
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    fn ts_first_element(&self) -> Option<Self::Element> { … }   // `first`, `last`, `dropLast()`:
    fn ts_last_element(&self) -> Option<Self::Element> { … }    // the reads a receiver may do
    fn ts_all_but_last(&self) -> Vec<Self::Element> { … }       // more directly
}
pub trait SwiftSequence<K>: SwiftElements<K> { seq_core!(); }
impl<K, S: SwiftElements<K> + ?Sized> SwiftSequence<K> for S {}
pub trait SwiftArrayLike<K>: SwiftElements<K> { seq_search!(); seq_array_like!(); }
impl<K: kind::ArrayLike, S: SwiftElements<K> + ?Sized> SwiftArrayLike<K> for S {}
```

`kind::Slice` (`[T]`), `kind::Iter` (every cloneable iterator), `kind::Set`, `kind::Dictionary`,
`kind::Text` (`str`) and `kind::Custom` (the program's own sequences and `AnySequence`) are
uninhabited markers, so their impls do not overlap. A call `xs.map(f)` infers the kind, because a
receiver has exactly one; autoderef is unchanged, since `Vec<T>` has no kind and `xs.map`
resolves on `[T]` as before. `SwiftArrayLike` is for the array-like kinds only, so Sets, Strings
and Dictionaries keep their own `contains`, `filter` and slicing (no E0034). The overrides the old
impls had (`[T]`'s `last` and `dropLast()`, `str`'s `first`) are the three hooks. Left as they
are: `SwiftIteratorSequence` (now only an iterator's `count` and `isEmpty`), `SwiftString` (the
String API, with `SwiftElements<kind::Text, Element = Character>` as its supertrait) and
`SequenceView`, the by-path view behind `extension Sequence`, which still expands the three macros
(it reads the same hooks). The compiler changes only the glue for the program's sequences
(`SwiftElements<kind::Custom>` in place of `SwiftSequence`).

**Generated code.** Identical: every benchmark binary built by this compiler has the same
instruction sequence as one built by the previous step's (all 12, `objdump` opcodes compared), and
`sorting`, `seqext` and `wordfreq` are also instruction for instruction main's.

**Benchmarks** (best of 7, interleaved; same machine code, so these are noise): actors 1.04,
binarytrees 1.05, fannkuch 0.99, graph 1.02, interpolation 1.01, nbody 0.99, parser 1.00,
seqext 0.93, sorting 0.97, spectralnorm 1.00, stdlibcore 0.99, wordfreq 0.99.

**What is left of §5.4** (the next stages): `SequenceView` and `SeqRef` become `SwiftElements`
of a view kind, so that the core's `extension Sequence` can be implemented for every
`S: SwiftElements<K>` and the compiler's by-path calls (`SequenceView::ts_map(&SeqRef(&s), f)`,
`TwinProbe`) collapse into plain method calls; that needs the core's extension trait to carry the
kind parameter, and `Collection`'s blanket `SequenceView` impl to move off `Vec<T>` so that
autoderef still picks `[T]`. Then `seq_core!`, `seq_search!` and `seq_array_like!` move into
`stdlib/Sequence.swift`, one PR each.

### 2.10 The core declares the numeric protocols (`Numeric.swift`; #481, stage a)

Stage (a) of §5.3's plan: the core declares the numeric protocols that the per-type members
belong to, and constraints name its traits. No member moves yet.

```swift
public protocol BinaryInteger: Numeric, Comparable, Hashable {}
public protocol FixedWidthInteger: BinaryInteger {}
public protocol SignedInteger: BinaryInteger, SignedNumeric {}
public protocol UnsignedInteger: BinaryInteger {}
public protocol FloatingPoint: SignedNumeric, Comparable {}
public protocol BinaryFloatingPoint: FloatingPoint {}
extension Int: BinaryInteger, FixedWidthInteger, SignedInteger {}   // and each other type
```

- **Declarations.** In the core, each of these six protocols lowers to a `pub trait` whose
  supertraits are the lowered inheritance list plus the runtime's trait of the same name
  (`trait FloatingPoint: ::rustyswift_rt::SignedNumeric + PartialOrd + ::rustyswift_rt::FloatingPoint`).
  The runtime's trait brings the operators, the literals, the conversions and the per-type
  members that have not moved. Numbers are not class references, so the protocol gets no `Rc`
  forwarding impl.
- **Conformances** are one `extension` per type, as Swift's `IntegerTypes.swift.gyb` and
  `FloatingPointTypes.swift.gyb` generate them. The core can write `impl FloatingPoint for f64`
  because the trait is its own. `Int64` and `Float64` are the Rust types of `Int` and `Double`, so
  they get no separate conformance; `UInt` (`usize`) and `UInt64` (`u64`) both get one.
- **Constraints.** In a program, `T: FloatingPoint` lowers to `T: ::rustyswift_core::FloatingPoint`
  (`numeric_trait_path`). In the core it is the core's own trait, through the ordinary
  protocol path.
- **Extensions.** The core's `extension FloatingPoint` and `extension BinaryInteger` (§2.5–§2.7)
  stay extension traits with a blanket impl, `impl<__N: crate::FloatingPoint> __CoreExt_… for __N`,
  instead of becoming defaults of the declaration. A program's `extension FloatingPoint` is
  implemented for `__N: ::rustyswift_core::FloatingPoint`. The checks that ask "is this Swift's
  protocol, not one the program declares" (`generic_numeric`, `generic_integer`) accept the
  core's declarations (`is_std_protocol`).
- `AdditiveArithmetic`, `Numeric` and `SignedNumeric` stay the runtime's, because programs conform
  their own types to them.

**Generated code.** Identical. The traits are markers: a `-C opt-level=3` program with
thirteen `@inline(never)` generic numeric functions (`squareRoot()` over `[Double]` and `[Float]`,
`rounded(.down)` + `truncatingRemainder`, `isFinite`/`isNaN`, the bit counts over `[Int]` and
`[UInt8]`, `isMultiple(of:)`, `numericCast`, `quotientAndRemainder`, `distance(to:)`/
`advanced(by:)`, negation over a `SignedInteger`, a `Double` stride) has the same per-function
instruction counts (95, 69, 64, 36, 34, 77, 79, 57, 40, 94, 58, 81, and 1,065 for `main`) and the
same opcode sequence. All 12 benchmark binaries have the same opcode sequence as the previous
step's.

**Tests.** `tests/run/stdlib_core_numeric_protocols.swift`: a generic function over each of the six
protocols, a composition (`FixedWidthInteger & SignedInteger`), `some BinaryInteger`, a `where`
clause, the program's own extensions of three of them, a protocol refining `FloatingPoint` with
`Double` conforming, and a generic struct over `BinaryFloatingPoint`. Its output equals swiftc's.

### 2.11 `FloatingPoint`'s requirements and constants (#481, stage b)

The core's `FloatingPoint` (§2.10) now declares the per-type requirements, and
`extension Double: FloatingPoint` / `extension Float: FloatingPoint` implement them, as Swift's
`FloatingPointTypes.swift.gyb` does. The runtime's `SwiftFloatingPoint` trait is gone.

| Moved | RustySwift (`stdlib/Numeric.swift`) | Removed from `rustyswift-rt` |
|---|---|---|
| `pi`, `infinity`, `nan`, `greatestFiniteMagnitude`, `leastNonzeroMagnitude`, `leastNormalMagnitude`, `ulpOfOne` | literals (`1.0 / 0.0`, `0.0 / 0.0`, `4.9406564584124654e-324`, …); `Float.pi` is `3.1415925`, rounded toward zero as Swift's is | `numeric.rs`: `SwiftFloatingPoint`, `float_impls!` |
| `magnitude` | `std.intrinsics.fabs(self)` | the same |
| `sign` | `self.is_sign_negative() ? .minus : .plus` | the same |
| `formSquareRoot()` | `self = std.intrinsics.sqrt(self)` | the same |
| `formTruncatingRemainder(dividingBy:)` | `self %= other` (Rust's `%` is C's `fmod`) | the same |

`std.intrinsics.sqrt` and `fabs` are generic over the private `FloatPrimitive` bound, so a
generic `extension FloatingPoint` cannot call them (§5.3), but a concrete `extension Double` can,
as Swift's standard library calls `Builtin.int_sqrt_FPIEEE64`. `round(_:)` stays the runtime's
(`SwiftRounding`) for now: it is an arity overload (`ts_round_1`), and `@_silgen_name` does not
yet apply to a protocol requirement and its witnesses. (It moved in §2.14.) The type environment now knows the types of
`leastNonzeroMagnitude`, `leastNormalMagnitude` and `ulpOfOne`, so `Double.ulpOfOne / 2` types its
literal as a `Double`.

The properties are not `@inlinable`, because that attribute is not accepted on a computed
property yet, but rustc inlines them across crates anyway (they are small leaf functions). The
generated code shows it. (§2.15 accepts the attribute, and the witnesses now carry it.)

**Generated code.** Identical. A `-C opt-level=3` program with thirteen `@inline(never)`
functions, compared with the previous step's compiler: `magnitude` summed over `[Double]` and
`[Float]`, `sign == .minus` counted, `formSquareRoot()`, `formTruncatingRemainder(dividingBy: 3)`,
`Float.pi`/`ulpOfOne`/`leastNormalMagnitude` in a loop, `Double` constants in comparisons, and,
through generic parameters, `magnitude`, `T.infinity` with `sign`, `T.nan`, and `squareRoot()`
with `truncatingRemainder`. Each has the same instruction count (77, 36, 54, 81, 73, 106, 65, 54,
27, 89, 65, 78, and 1,172 for `main`), and the whole binary has the same opcode sequence. So do
§2.10's program and all 12 benchmark binaries.

**Tests.** `tests/run/stdlib_core_float_requirements.swift`: every constant of `Double` and
`Float`, printed concretely and through a generic parameter; `magnitude` and `sign` of negatives,
-0.0 and NaNs; `formSquareRoot()` and `formTruncatingRemainder(dividingBy:)` with negative operands.
Its output equals swiftc's. The runtime's unit tests lose their float assertions.

### 2.12 Sequence views are a receiver kind (#470, stage 2)

The second stage of §5.4: `SequenceView` and `SeqRef` no longer carry a copy of the algorithms.
Before, `SequenceView` expanded `seq_core!`, `seq_search!` and `seq_array_like!` a second time, and
the compiler reached them by path (`SequenceView::ts_map(&SeqRef(&s), f)`) because the trait is not
in the prelude. Now a view is one more kind of receiver of the one element source (§2.9):

```rust
pub mod kind { … pub enum View {} }                    // array-like, as Slice, Iter and Custom
impl<S: IntoIterator + Clone> SwiftElements<kind::View> for SeqRef<'_, S> { … }
pub struct ViewRef<'a, S: ?Sized>(pub &'a S);
impl<S: SequenceView + ?Sized> SwiftElements<kind::View> for ViewRef<'_, S> { … } // forwards the hooks
```

- **A value of a generic `S: Sequence`**: `s.map(f)` is the method call `SeqRef(&s).ts_map(f)`,
  resolved through the prelude's `SwiftSequence<K>` like any other receiver.
- **`self` in an `extension Sequence`** (`__S: SequenceView`): `map(f)` is
  `ViewRef(&(*self)).ts_map(f)`. It was `(*self).ts_map(f)`, resolved through the `__S` bound.
- The view's own members (`lazy`, `joined`, `joined(separator:)`, `underestimatedCount`, which
  is the core's since §2.24, and the `ts_elems`/`ts_to_array` the lowering uses) stay on
  `SequenceView`, by path.

The wrappers are what keep each receiver's kind unique. A blanket `SwiftElements<kind::View>` for
every `SequenceView` is coherent (the kind differs from every other impl's), but every
`Collection` is a `SequenceView`, so a range would have the kinds `Iter` and `View` and `r.map(f)`
could not infer one. The issue's plan was to take `Vec<T>` out of `Collection`'s blanket
`SequenceView` impl; the wrappers need no change to which types are views, and leave the
program's `extension Sequence` impls (and their shadowing, §1.3) as they are.

Not changed: `TwinProbe` (#384) picks between the program's own `extension Sequence` and
`extension Collection` members, not the runtime's, so it stays. `Collection` keeps its own
algorithms, for a value of a generic `C: Collection` and `self` in an `extension Collection`: its
`firstIndex(where:)` returns `C.Index`, not an offset.

**Generated code.** 11 of the 12 benchmark binaries have the same opcode sequence as `main`'s.
`seqext`, whose `countOdd()` is `reduce` on `self` in an `extension Sequence`, has the same
instruction count in every function of the program and the runtime but two: `main` no longer
inlines `ts_set` (`Set(xs)`, called once), so `main` is 704 → 562 instructions and `ts_set` (99)
and `HashSet::extend` (160) appear out of line, +106 in total (74,642 → 74,748). Instructions
executed, by callgrind, are 434,849,343 → 434,841,977.

**Benchmarks** (best of 7, interleaved; the outliers rerun best of 9): actors 1.00,
binarytrees 0.99, fannkuch 0.98, graph 1.16 (rerun 0.96), interpolation 0.99, nbody 1.00,
parser 1.00, seqext 1.03 (rerun 1.01), sorting 0.91 (rerun 1.08), spectralnorm 1.00,
stdlibcore 1.04 (rerun 1.00), wordfreq 0.99. `graph`, `sorting` and `stdlibcore` are the same
machine code as `main`'s, so their swings are the machine's.

### 2.13 The first sequence algorithms (`Sequence.swift`; #470, stage 2)

With one element source for every receiver (§2.9, §2.12), the standard library can declare
`extension Sequence` once and reach them all. The first eight algorithms move:

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_core!`) |
|---|---|---|
| `contains(where:)`, `allSatisfy(_:)`, `first(where:)` | `for e in self { if … { return … } }` | `contains__where`, `allSatisfy`, `first__where` |
| `count(where:)`, `reduce(_:_:)` | a `fold` of `ts_elems()` | `count__where`, `ts_reduce` |
| `reduce(into:_:)` | `for e in self { update(&acc, e) }` | `reduce__into_` |
| `min()`, `max()` (`where Element: Comparable`) | a `fold` of `ts_elems()` into an `Element?` | `ts_min`, `ts_max` |

**Lowering.** The core's `extension Sequence` is an extension trait with the receiver's kind as
a parameter, implemented for every receiver of the runtime's algorithms:

```rust
pub trait __CoreExt_…<__K, Element> { fn contains__where(&self, …) -> bool; … }
impl<__K, Element: Clone, __S: ?Sized + ::rustyswift_rt::SwiftElements<__K, Element = Element>>
    __CoreExt_…<__K, Element> for __S { … }
```

`__K` has to be a parameter of the trait, not only of the impl, where it would be unconstrained.
A method call infers it as it infers the runtime's own traits' (a receiver has one kind), so
`xs.contains(where: p)` on an Array, a range, a Set, a Dictionary or a String, `SeqRef(&s)` for a
generic `S: Sequence`, and `ViewRef(&(*self))` in a program's `extension Sequence` all resolve to
the one implementation. `Element` is `~Escapable` (§2.4): a receiver's elements may be references.
In the body, `self` is a receiver already, so it is not wrapped in `ViewRef`, and `for e in self`
is `SwiftElements::ts_elems(self)`. A program's extension of a type still shadows a member
(`extension Array where Element == Int { func allSatisfy … }`, tested): an inherent or nearer
trait method wins as before. A program's `extension Sequence` that declares one of these names
was ambiguous with the runtime's version and is ambiguous with the core's.

**Iteration.** Three changes keep the generated code the runtime's:

- `for e in self` in the core's extensions of `Sequence` and the collection protocols owns its
  elements (`liveness.rs`, `owned_elem_fors`): `ts_elems` yields them by value, so the loop never
  borrows and an element is not cloned before it is passed on. A program's loops are left as they
  were; this stage changes no program's lowering.
- A core loop over `self` that leaves only by `return` (no `break`, `continue`, `throw`, `try`,
  `await`, `defer` or assignment, `only_returns_leave`) iterates internally:
  `if let ControlFlow::Break(r) = Iterator::try_for_each(&mut it, |e| { …; Continue(()) }) {
  return r }`, and `return v` in the body is `return ControlFlow::Break(v)`. A `for` loop calls
  `next()`; `try_for_each` uses the receiver's own `try_fold`, which steps a closed range or a
  `Set` faster. Without it, `(1...n).contains(where:)` ran 1.67× the instructions and
  `Set.allSatisfy` stopped late.
- An algorithm that carries a value from element to element is a `fold`. A loop body that
  reassigns `acc = f(acc, e)` cannot be a closure (it would move a captured variable), and as a
  `for` loop `(1...n).reduce(0, f)` lost LLVM's closed form (22 → 15,045 instructions for
  `n = 3000`). `reduce(_:_:)` passes `consume initialResult` so the fold takes it without a copy.

`reduce(into:_:)` is not `@inlinable`: the runtime's version was not `#[inline]`, and with the
hint LLVM inlines a `Dictionary` update's closure differently, 4% slower.

A throwing closure needs nothing here: the caller wraps it (`ts_try_pred`, `ts_try_run`) and the
algorithm only has to stop at the same element, which the internal iteration does.

**Generated code.** A program calling each algorithm on Arrays, ranges, closed ranges, Sets,
Dictionaries' values, Strings and a generic `S: Sequence` (`n = 3000`), the function's own
instructions (static) and the instructions it executes, by callgrind, `main` → this change:

| Function | Static | Executed | Ratio |
|---|---|---|---|
| `containsWhereInts`, `containsWhereStrings`, `firstWhereInts`, `firstWhereStrings` | same | same | 1.000 |
| `containsWhereClosed` | 19 → 18 | 18,006 → 18,005 | 1.000 |
| `firstWhereClosed` | 44 → 47 | 13,350 → 13,349 | 1.000 |
| `allSatisfySet`, `allSatisfySetAll`, `containsWhereSetNone`, `firstWhereSetNone` | +2 to +4 | 15,088 → 15,085 | 1.000 |
| `countWhereInts` | 17 → 16 | 27,006 → 18,006 | 0.667 |
| `countWhereClosed` | 40 → 37 | 42,005 → 32,006 | 0.762 |
| `countWhereSet` | 74 → 41 | 19,480 → 17,167 | 0.881 |
| `countWhereText` | 331 → 324 | 453,043 → 440,600 | 0.973 |
| `reduceInts`, `reduceRange`, `reduceStrings` | same | same (`reduceRange` is 22, closed form) | 1.000 |
| `reduceSet`, `reduceIntoSet` | 27 → 29, same | −18, −10 | 0.999 |
| `reduceIntoDict` | same | 1,422,634 → 1,428,434 | 1.004 |
| `minInts`, `maxInts`, `minDoubles`, `maxStrings`, `minClosed`, `maxRange`, `maxDict` | same | same | 1.000 |
| `minSet`, `maxClosedMap` | same | −20, −48 | 0.999, 1.000 |
| `genericContains`, `genericMax` (`S: Sequence`) | 93 → 97, same | same, −10 | 1.000 |

`count(where:)` is faster: the runtime's counted `map(f).filter(…)`; the fold adds to the count directly.
`reduce(into:)` on a `Dictionary` is the one regression, +0.4% (+5,800 of 1.42M instructions).
The `Set` early exits are 2 to 4 instructions larger and 3 fewer executed.

**Benchmarks.** 11 of the 12 benchmark binaries have the same opcode sequence as `main`'s.
`seqext` (whose `countOdd()` is `reduce` on `self` in an `extension Sequence`) differs: 74,748 →
74,685 instructions, and 434,844,598 → 465,491,753 executed (+7.0%). The moved code is not the
cause: built with `-C codegen-units=1`, both run 455.18M instructions (455,181,411 and
455,187,182). In the default build rustc partitions the program differently, `main` inlines the
program's `String` `largest()` and `HashSet::extend` (535 → 998 instructions), and the `Array`
`countOdd()` loop, short of a register, is no longer unrolled. The time does not follow: `seqext`
runs 1.01, 1.03, 1.00 and 1.04 of `main`'s (best of 7, 11, 41 and 41).

Best of 7, interleaved, against `main` (the outliers rerun best of 11): actors 0.97,
binarytrees 0.93 (rerun 1.08), fannkuch 1.00, graph 0.98, interpolation 0.98, nbody 1.00,
parser 1.00, seqext 1.01 (rerun 1.03), sorting 1.09 (rerun 0.99), spectralnorm 1.00,
stdlibcore 1.00, wordfreq 1.00. `binarytrees` and `sorting` are the same machine code as
`main`'s.

**What is left of `seq_core!`**: `forEach`, `map`, `compactMap`, `flatMap`, `enumerated`,
`firstIndex(where:)`, `min(by:)`, `max(by:)`, `sorted()`, `sorted(by:)`, `first`, and the
`makeIterator` glue. The ones that build an Array need `collect`'s exact size from a
`TrustedLen` iterator to match the runtime (a RustySwift `append` loop reserves only the
underestimated count); `sorted` and the `by:` forms take a comparator that may throw, which the
caller wraps as it wraps a predicate. `seq_search!` and `seq_array_like!` (`filter`, `prefix`,
`split`, slicing), and `Collection`'s own algorithms, move after them.

### 2.14 The integer requirements and `round(_:)` (#481, stage c)

`@_silgen_name` now applies to a protocol's requirements, properties included, and to the
computed properties of the core's extensions as well as their methods. A requirement and its
witnesses carry the same attribute, so they get the same Rust name:

```swift
public protocol BinaryInteger: Numeric, Comparable, Hashable {
    associatedtype Magnitude
    var magnitude: Magnitude { get }
    static var isSigned: Bool { get }
    @_silgen_name("ts_max") static var max: Self { get }
    @_silgen_name("ts_min") static var min: Self { get }
    static var bitWidth: Int { get }
}
extension Int8: BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Magnitude = UInt8
    public var magnitude: UInt8 { self.unsigned_abs() }
    @_silgen_name("ts_max") public static var max: Int8 { 127 }
    …
}
```

The call lowering already names `Int.max` `i64::ts_max()` (`METHOD_RENAMES`: Rust's `Ord::max`
has the name), and `x.round(.down)` `ts_round_1` (`ARITY_RENAMES`: `round()` is an overload by
arity). Before, only a declaration of the core's extensions could take such a name, so a
requirement and its witnesses could not agree on one, and these stayed in the runtime.

| Moved | RustySwift (`stdlib/Numeric.swift`) | Removed from `rustyswift-rt` |
|---|---|---|
| `magnitude`, `Magnitude` | `self.unsigned_abs()` (signed), `self` (unsigned); `typealias Magnitude = UInt8` | `numeric.rs`: `SwiftInteger`, `int_impls!`, `UnsignedAbsShim` |
| `max`, `min` | literals (`127`, `-128`, …) | the same |
| `bitWidth` | literals | the same |
| `isSigned` | `true`/`false` (new: the runtime had none) | — |
| `round(_:)` | a `switch` over the rule, `std.intrinsics.round`/`round_ties_even`/`ceil`/`floor`/`trunc` | `numeric.rs`: `SwiftRounding`, `rounding_impls!` |

- **Witnesses of foreign types.** `extension Int8: BinaryInteger` lowers to `impl BinaryInteger for
  i8`; a `typealias` in it that names one of the protocol's associated types is now the impl's
  `type Magnitude = u8`, as it was in a type's own declaration.
- **Shadowing.** A static member of an extension of a standard type is no longer renamed when an
  `extension Sequence` has an instance method of the same name (#358's `ts_Int_max`): §2.13's
  `Sequence.max()` (§2.13) would otherwise rename `Int.max`'s witness.
- **`switch` over a rounding rule.** A `case .down:` pattern on a `FloatingPointRoundingRule`
  resolves to the runtime's enum, as `.minus` does for `FloatingPointSign`; programs can switch
  over a rule too.
- **Where the requirements are.** Swift declares `max`, `min` and the static `bitWidth` on
  `FixedWidthInteger`. Here every integer type is fixed-width and the core's `extension
  BinaryInteger` (`advanced(by:)`, `distance(to:)`, §2.16) is written with them, so they stay required by
  `BinaryInteger`, as the runtime's `SwiftInteger` was. Swift's instance `bitWidth` is not added:
  in Rust it would make `Int.bitWidth` ambiguous with the static one.

The witnesses were written without `@inlinable` (§2.11: not yet accepted on a computed
property), and rustc inlines them across crates, as it did the runtime's. §2.15 adds it.

**Generated code.** Identical. A `-C opt-level=3` program with fourteen `@inline(never)`
functions, compared with `main`'s compiler: `magnitude` summed over `[Int]` and `[Int8]`,
`Int.max`/`Int.min` and `Int8.max`/`Int8.min` in loops, the four `bitWidth`s, and through generic
parameters `T.min` with comparisons, `magnitude` mapped, `T.bitWidth` with `T.max`; `round(.down)`
over `[Double]`, `round(.toNearestOrEven)` over `[Float]`, `rounded(rule)` with a rule argument,
`rounded()`, a generic `round(.awayFromZero)`, and `advanced(by:)`/`distance(to:)` over `[Int16]`.
Each has the same instruction count (78, 26, 51, 22, inlined, 156, 2, inlined, 89, 89, 89, 89,
171, 51, and 1,457 for `main`), and the whole binary has the same opcode sequence.

**Benchmarks.** All 12 benchmark binaries have the same opcode sequence as §2.13's (against `main`,
`seqext` differs as §2.13 describes). Best of 7, interleaved against `main` (`graph` rerun best of
11): actors 1.00, binarytrees 1.02, fannkuch 1.00, graph 0.93 (rerun 0.94: the same machine code),
interpolation 1.01, nbody 1.00, parser 1.00, seqext 0.98, sorting 0.98, spectralnorm 1.01,
stdlibcore 1.01, wordfreq 0.99.

**Tests.** `tests/run/stdlib_core_integer_requirements.swift`: `max`, `min`, `bitWidth` and
`isSigned` of every integer type, `magnitude` of negatives and `Int.min`, the same through
`FixedWidthInteger` and `BinaryInteger` parameters, every rounding rule on `Double` and `Float`
(halves, negative halves, -0.4, NaN, infinity) concretely and through a `FloatingPoint` parameter,
and a `switch` over a rule. Its output equals swiftc's. The runtime's unit tests lose their
assertions of the moved members.

### 2.15 `@inlinable` on computed properties

A computed property of a struct, an enum or an extension takes `@inlinable` and `@inline(…)`
(`@inline(__always)`, `@inline(never)`). They go on each function the property lowers to, the
getter and the setter (`ts_set_…`), as `#[inline]`, `#[inline(always)]` or `#[inline(never)]`.
Other Rust attributes on a computed property are still an error: which of the functions they
belong to is a guess. A class's properties lower through the object model and still take none.

```swift
@inlinable public var magnitude: UInt8 { self.unsigned_abs() }    // #[inline] fn magnitude(&self) -> u8
@inlinable public var half: Int { get { x / 2 } set { x = newValue * 2 } }  // both #[inline]
```

The core uses it: every computed witness of `Numeric.swift` (the floating-point constants,
`magnitude`, `sign`, and §2.14's integer requirements) and `isNaN`, `isZero`, `isFinite` and
`isInfinite` in `FloatingPoint.swift` are now `@inlinable`, as Swift's are.

**Generated code.** Identical. rustc already inlined these small leaf functions across crates.
§2.14's integer program, a floating-point program of eight `@inline(never)` functions
(`magnitude` summed, `isNaN`, `isFinite` on `[Float]`, `isInfinite || isZero`, generic `isFinite &&
!isNaN` and `magnitude`, the constants, `sign == .minus`) and all 12 benchmark binaries have the
same opcode sequence as without the attribute.

**Tests.** `tests/run/inlinable_properties.swift`: `@inlinable` on a computed property, on a static
one, on one with a setter, on an extension's and on an enum's, and `@inline(__always)` on a
`get`-block property. Its output equals swiftc's.

### 2.16 `Strideable` (#481, stage d)

The core declares `Strideable`, the last numeric protocol the runtime did not have. The numbers
conform to it in `Numeric.swift`, as Swift's gyb files make them:

```swift
public protocol Strideable: Comparable {
    associatedtype Stride: Comparable, SignedNumeric
    func distance(to other: Self) -> Stride
    func advanced(by n: Stride) -> Self
}
public protocol BinaryInteger: Numeric, Comparable, Hashable, Strideable where Stride == Int { … }
public protocol FloatingPoint: SignedNumeric, Comparable, Strideable where Stride == Self { … }
extension Int8: Strideable, BinaryInteger, FixedWidthInteger, SignedInteger {
    public typealias Stride = Int
    @inlinable @track_caller
    public func advanced(by n: Int) -> Int8 { self._advanced(by: n) }
    @inlinable @track_caller
    public func distance(to other: Int8) -> Int { self._distance(to: other) }
    …
}
extension Double: Strideable, FloatingPoint, BinaryFloatingPoint {
    public typealias Stride = Double
    @inlinable public func advanced(by n: Double) -> Double { self + n }
    @inlinable public func distance(to other: Double) -> Double { other - self }
    …
}
```

- **Constraints.** `T: Strideable` names the core's trait, and `T.Stride` its associated type.
  `Strideable` has no runtime trait, so unlike the other numeric protocols (§2.10), the core's
  declaration gets no runtime supertrait.
- **The integers' witnesses.** The overflow checks of `advanced(by:)` and `distance(to:)` (§2.6)
  stay in one generic `extension BinaryInteger`, renamed `_advanced(by:)` and `_distance(to:)`, and
  each integer type's witnesses forward to them. Swift gives the witnesses once, as the protocol
  extension's defaults. Here that would be a blanket `impl<T: BinaryInteger> Strideable for T`,
  and `BinaryInteger` refines `Strideable`, so the impl would need itself (a cycle). The
  extension keeps `Self(…)` and `Int(self)`, which lower to `ts_int_convert`. A free generic
  function's `T(…)` lowers to `ts_convert` instead. Its checks are two-sided where
  `ts_int_convert`'s are not, and that cost six instructions in a loop over `[Int16]`.
- **The floats' witnesses.** These are per type, as #481 planned. The `extension FloatingPoint`
  members of §2.5 are removed.
- **`Stride` for the floats.** `FloatingPoint` requires `Stride == Self`. Swift does not, though
  `Double`'s and `Float`'s strides are themselves. Generic code over `T: FloatingPoint` keeps
  `x.advanced(by: x)`, as before.
- **Extensions.** A program's `extension Strideable` is lowered as the other numeric protocols'
  extensions are (`foreign_extension`). In it, and in an `extension BinaryInteger` or
  `FloatingPoint`, a bare `Stride` (and an integer's `Magnitude`) is `Self::Stride`.

Not done here (all three are done in §2.17):
- A program's own type cannot conform. Its witnesses' parameter conventions are inferred
  (`borrowing other: Day`), and the core's requirement takes `Self` by value. Its `Stride` is not
  inferred, and `Strideable` does not derive `PartialEq` as `Comparable` does. The fix is for
  the compiler to read the core's protocols, as it reads its free functions (§6 step 7).
- `stride(from:to:by:)` is still written over `AdditiveArithmetic & Comparable` (§2.1). It needs a
  program's types to conform first.
- `where T.Stride == Int` on a function is not accepted yet (a same-type requirement on an
  associated type with a concrete type).

**Generated code.** Identical, against `main`'s compiler. A `-C opt-level=3` program with seven
`@inline(never)` functions has the same opcode sequence: `advanced(by:)` and `distance(to:)` over
`[Int16]`, `[UInt]` and `[Double]`, the same through `T: BinaryInteger` (`Int16`, `UInt`) and
`T: FloatingPoint` (`Double`, `Float`), and `stride(from:to:by:)` over `Int` and
`stride(from:through:by:)` over `Double`. So do §2.14's integer program, §2.15's floating-point
program and all 12 benchmark binaries (the same as §2.15's).

**Tests.** `tests/run/stdlib_core_strideable.swift` covers:
- generic functions over `T: Strideable` returning `T.Stride` or taking one, with integers of
  several widths, `Double` and `Float`;
- `Strideable & Hashable`;
- the same through `BinaryInteger`, `FixedWidthInteger` and `FloatingPoint`;
- an `extension Strideable` using `Stride`, and `extension BinaryInteger` and `FloatingPoint`
  using `Stride` and `Magnitude`;
- the extremes (`UInt.max`, `Int.min`, `Int32.min` to `Int32.max`).

Its output equals swiftc's. `stdlib_core_advanced_trap.swift` still traps at the caller.

### 2.17 A program's `Strideable` types, `stride` over `Strideable` (#481)

The leftovers of §2.16. The compiler now reads the core's protocols from its interface
(`Index::core`, which #503 added for property requirements), so a program's type can conform:

```swift
struct Day: Strideable {
    var n: Int
    func distance(to other: Day) -> Int { other.n - n }
    func advanced(by k: Int) -> Day { Day(n: n + k) }
}
print(stride(from: Day(n: 1), to: Day(n: 15), by: 7).map { $0.n })   // [1, 8]
func steps<T: Strideable>(_ a: T, _ b: T) -> Int where T.Stride == Int { a.distance(to: b) * 2 }
```

**A program's type conforming** (`tests/run/strideable_conformance.swift`).
- **Witnesses.** A conformance to a protocol the program does not declare but the core does is
  routed like one to the program's own protocols (`Lcx::protocol_info`): the members that
  witness its requirements go into `impl ::rustyswift_core::Strideable for Day`. The core's
  requirement names join the program's in the borrow inference's exclusions (C2,
  `param_candidates`), so `distance(to other: Day)` takes `Day` by value, as the requirement
  declares, and calls of it on a generic `T` pass it by value too.
- **`Stride`** is inferred from the witnesses against the core's requirements
  (`infer_assoc_type` reads the protocol's own index), or taken from a `typealias Stride`.
- **Comparison.** Swift gives a `Strideable` type `==` and `<` in `extension Strideable`
  (`x.distance(to: y) == 0`, `> 0`), and uses them even where the stored properties could be
  compared: `Day(n: 1, tag: "a") == Day(n: 1, tag: "b")` is `true`. Deriving `PartialEq` and
  `PartialOrd` would compare the fields instead. A blanket `impl<T: Strideable> PartialEq for T` in
  the core conflicts with every other impl, so the compiler writes the two operators for the
  type (`strideable_ops`), with borrowed operands, as if the program had declared them; a `==` or
  `<` the type declares replaces its own. `Hashable` still hashes the fields, as Swift's
  synthesized `hash(into:)` does.

**`stride` over `Strideable`** (`tests/run/stride_strideable.swift`). `stride(from:to:by:)` and
`stride(from:through:by:)` take `T: Strideable` and `by stride: T.Stride`, as Swift's do. So
`stride(from: UInt8(10), to: 0, by: -3)` now compiles (the stride is an `Int`), and so does a
program's type. Each step is a new requirement, Swift's `_step`, which the core declares as
`static func _step(after current: Self, from start: Self, by stride: Stride, index n: Int) -> Self?`:
- its default, in `extension Strideable`, is `current.advanced(by: stride)`;
- the integers' witnesses call `_advancedIfRepresentable(by:)` (`Integers.swift`), the
  non-trapping `_advanced(by:)`, so a stride ends where the next value would overflow;
- the floats' are `Double(n).mul_add(stride, start)`, fused like `addingProduct`.

The runtime's `_strideStep` and `AdditiveArithmetic::ts_stride_step` are gone. This needed three
compiler changes:
- In the core, an extension member of a numeric protocol it declares that implements one of
  its requirements is the requirement's default in the trait (`lower_items`). Before, every
  such member went into the extension trait (`foreign_extension`), which a program's type does
  not implement.
- A static default that takes or returns `Self` (`-> Self?`) gets `where Self: Sized`; the trait
  itself is not `Sized`.
- `T.Stride.zero` is `<T::Stride as ::rustyswift_rt::AdditiveArithmetic>::zero()`. A call of a
  core function with a parameter typed `T.Stride` types its arguments separately
  (`core_assoc_args`): the arguments typed `T` share one numeric type (`Int8` in
  `stride(from: Int8(1), to: 5, by: 2)`), and the stride has that type's `Stride` (`Int`). The
  number types' associated types are read from the `where` clauses of the core's protocols
  (`ProtocolInfo::same_types`: `BinaryInteger`'s `Stride == Int`). The core's interface does not
  carry the conformance extensions (`extension Int8: Strideable { typealias Stride = Int }`).

**`where T.Stride == Int`** (`tests/run/where_assoc_concrete.swift`). A same-type requirement
on an associated type of a core protocol lowers like one on a program's protocol:
`T: ::rustyswift_core::Strideable<Stride = i64>` (`assoc_same_type`), also through a refining
protocol (`T: BinaryInteger`).

**Generated code.** Identical opcode sequences, against `main`'s compiler, for four
`@inline(never)` loops at `-O`: `stride(from:to:by:)` over `Int`, `stride(from:through:by:)` over
`Double`, and the two over `UInt8` and `Int16` (132, 116, 78 and 80 instructions).

**Tests.** The three tests above. Each output equals swiftc's (with `Array(stride(…))` where
Swift prints a `StrideTo`). They cover a struct with an inferred `Stride`, an extension
conformance with a declared `Stride = Double`, an enum, a declared `==`, `Hashable`, `sorted()`
and `min()`, generic functions over `T: Strideable`, integer overflow at the end of a stride,
float strides, and `where T.Stride == Int` / `== Double` through `Strideable` and
`BinaryInteger`.

### 2.18 `forEach`, `firstIndex(where:)` and `first` (`Sequence.swift`; #470, stage 2)

Three more members of `seq_core!` move into the core's `extension Sequence` (§2.13):

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_core!`) |
|---|---|---|
| `forEach(_:)` | `for e in self { body(e); if rustyswift_rt.errors.ts_try_stopped() { return } }` | `forEach` |
| `firstIndex(where:)` | `var i = 0; for e in self { if predicate(e) { return i }; i += 1 }; return nil` | `firstIndex__where` |
| `first` | `ts_first_element()` (the receiver's hook, §2.9) | `ts_first` |

- **Stopping after a throw.** The runtime's `forEach` read `ts_until_stopped(ts_elems())`: once a
  throwing closure's wrapper records an error, the next element is not taken, so a `forEach` over
  an endless sequence ends. The core says the same after each call to `body`. To name the check,
  the standard library may now use the runtime as a crate, as it uses `std`
  (`rustyswift_rt.errors.ts_try_stopped()`); a program still may not (`is_extern_crate`,
  `implicit_member`).
- Both loops leave only by `return`, so they iterate internally (`try_for_each`, §2.13).
  `firstIndex(where:)`'s `i += 1` is a compound assignment, which a closure may do.
- `firstIndex(where:)` stays an offset, on every sequence, as the runtime's was. Swift declares it
  on `Collection`, where it returns an `Index`; that difference is unchanged.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. A
`-C opt-level=3` program calling each member on Arrays of `Int` and `String`, half-open and closed
ranges, a `Set`, a `Dictionary`, a `String` and a generic `S: Sequence` (`n = 3000`), the
function's own instructions (static) and those it executes, by callgrind, `main` → this change:

| Function | Static | Executed | Ratio |
|---|---|---|---|
| `forEachInts` | 46 → 50 | 5,275 → 5,275 | 1.000 |
| `forEachStrings` | 73 → 64 | 902,788 → 902,785 | 1.000 |
| `forEachRange`, `forEachClosed`, `forEachSet`, `forEachDict`, `forEachText` | same | same, −13, −6 | 1.000 |
| `firstIndexInts`, `firstIndexRange`, `firstIndexClosed` | same | same, same, +1 | 1.000 |
| `firstIndexStrings` | same | 612,326 → 618,326 | 1.010 |
| `firstIndexSet` (no match) | same | 43,795 → 46,799 | 1.069 |
| `firstInts`, `firstStrings`, `firstSet`, `firstText`, `firstRange` | same | same | 1.000 |
| `genericForEach`, `genericFirstIndex` (`S: Sequence`) | — | +5, +4 | 1.000 |

`firstIndex(where:)` on a `Set` that has no match executes one more instruction per element, and
on an Array of `String`s two: the runtime's `position` carries the offset in `try_fold`'s
accumulator, and the loop keeps the captured `i` in the closure's environment.

**Tests.** `tests/run/stdlib_core_sequence.swift` gains each member on every kind of receiver,
through a generic function and in the program's own extensions, and a throwing `forEach` over an
endless sequence of the program's and over `1...`. Its output equals swiftc's. The runtime's unit
tests lose their asserts of the three members.

**What is left of `seq_core!`**: `map`, `compactMap`, `flatMap`, `enumerated`, `min(by:)`,
`max(by:)`, `sorted()`, `sorted(by:)` and `makeIterator`. (The comparator forms and `sorted()`
moved next, §2.19.)

### 2.19 The comparator algorithms: `borrowing` in function types (`Sequence.swift`; #470, stage 2)

`min(by:)`, `max(by:)`, `sorted()` and `sorted(by:)` move out of `seq_core!`:

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_core!`) |
|---|---|---|
| `min(by:)`, `max(by:)` | a `fold` of `ts_elems()` into an `Element?`, as `min()` (§2.13) | `min__by`, `max__by` |
| `sorted(by:)` | `var result = Array(self); result.sort(by: areInIncreasingOrder); return result` | `sorted__by` |
| `sorted()` (`where Element: Comparable`) | `var result = Array(self); result.sort(); return result` | `sorted` |

**`borrowing` in function types.** The runtime's comparators took `(&T, &T)`, so that sorting
does not copy elements, and the call lowering passes closures of that shape. The standard library
now declares them that way, with Swift's parameter modifier:

```swift
public func min(by areInIncreasingOrder: (borrowing Element, borrowing Element) -> Bool) -> Element?
```

- The parser accepts `borrowing` before a function type's parameter, as it accepts `inout`: the
  parameter type is `borrowing·<T>` (`ast::BORROWING_TYPE`), which lowers to `&T`. `consuming`
  is still refused. In a program, the type is an error ("`borrowing` in function types is not
  supported", `tests/fail/borrowing_function_type.swift`): a program's closures for it would
  receive references their bodies do not expect.
- A call of such a function value lends its arguments: `areInIncreasingOrder(e, m)` is
  `areInIncreasingOrder(&e, &m)`, the places themselves (`Lcx::place`), never copies.
- Passed on to another algorithm's comparator (`result.sort(by: areInIncreasingOrder)`), the
  parameter moves into it, as the runtime's `sorted(by:)` gave its own `F` to `sort_by`. Lent as
  `&mut F`, the closure was called through `<&mut F as FnMut>::call_mut`, which LLVM left out of
  line in `sorting` (+1.3% executed).
- `Array(self)` in the standard library's `extension Sequence` is the receiver's elements as a
  `Vec`, `SwiftElements::ts_element_array(self)`: a new provided method of `SwiftElements`,
  `self.ts_elems().collect()`, which is what the runtime's `sorted` collected.

A throwing comparator is still refused, as before ("error is not handled", the call site's
lowering, not the algorithm's).

**Generated code.** `sorting`'s binary has the same instruction count, and runs the same number of
instructions (3,153,098,345 → 3,153,098,347, callgrind). The other 9 benchmark binaries
that do not sort have the same opcode sequence as `main`'s. `graph` and `wordfreq` sort once each
(`degrees.keys.sorted()`, a `Dictionary`'s `sorted(by:)`). In the default build, rustc
partitions them differently, and a `HashSet` `contains` and a `Dictionary` default subscript are
inlined elsewhere: −0.4% and −0.1% instructions executed. Built with `-C codegen-units=1`, both
have the same opcode sequence as `main`'s. The times are the same (best of 11: graph 0.98,
wordfreq 0.99, sorting 1.04).

A program calling each algorithm (`n = 3000`) on Arrays of `Int`, `String`, `Double` and structs,
ranges, a `Set`, a `Dictionary`, a `String`, a function value (`sorted(by: byAge)`) and a generic
`S: Sequence`, in instructions executed, `main` → this change:

| Function | Executed | Ratio |
|---|---|---|
| `minByInts`, `minByStructs`, `maxByClosed`, `minBySet`, `maxByDict`, `genericMinBy` | same | 1.000 |
| `maxByStrings` | 1,139,513 → 1,130,492 | 0.992 |
| `maxByText` (a `String`'s `Character`s) | 779,273 → 827,269 | 1.062 |
| `sortedInts`, `sortedStrings`, `sortedDoubles`, `sortedText`, `sortedByStrings`, `sortedByStructs` | same (±3) | 1.000 |
| `sortedRange`, `sortedByInts`, `sortedByDict` | −1,058, −18,721, −11,646 | 0.963, 0.960, 0.983 |
| `sortedSet` | 498,308 → 504,923 | 1.013 |
| `sortedByFn` (`sorted(by: byAge)`) | 18,230,884 → 18,277,381 | 1.003 |
| `genericSorted` | 1,006,387 → 1,006,331 | 1.000 |

`max(by:)` over a `String` is now inlined into its caller (39 → 412 instructions), and it runs 6%
more instructions there than in the runtime's out-of-line copy.

**Tests.** `tests/run/stdlib_core_sequence.swift` gains the four algorithms on every kind of
receiver, with ties (`min(by:)` and `max(by:)` return the first of equal elements, `sorted(by:)`
is stable), a function value as the comparator, through a generic function and in the program's
own `extension Sequence`. Its output equals swiftc's. The runtime's unit tests lose their asserts
of the four algorithms and sort their unordered results with a local helper.

**What is left of `seq_core!`**: `map`, `compactMap`, `flatMap`, `enumerated` and
`makeIterator`, the algorithms that build an Array from a closure's results (§2.13).

### 2.20 The element searches: `@_arrayLike` and `borrowing` elements (`Sequence.swift`; #470, stage 3)

`seq_search!` begins to move. Its members need two things the core's `extension Sequence` could
not say: that they are for the array-like receivers only, and that their element parameter takes
an element or a borrow of one. Both are spelled in Swift and lowered by the compiler, in the
standard library only (#470, the accepted design):

```swift
@_arrayLike
extension Sequence where Element: Equatable {
    public func contains(_ element: borrowing Element) -> Bool {
        for e in self {
            if e == element {
                return true
            }
        }
        return false
    }
    // firstIndex(of:), index(of:), lastIndex(of:)
}
```

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_search!`) |
|---|---|---|
| `contains(_:)` | `for e in self { if e == element { return true } }; return false` | `ts_contains` |
| `firstIndex(of:)` | `var i = 0; for e in self { if e == element { return i }; i += 1 }; return nil` | `firstIndex__of` |
| `index(of:)` | `firstIndex(of: element)` | `index__of` |
| `lastIndex(of:)` | the same loop, keeping the last offset | `lastIndex__of` |

- **`@_arrayLike`.** The runtime expanded `seq_search!` in `SwiftArrayLike<K>`, implemented for
  the kinds `kind::ArrayLike` marks (slices, iterators, the program's sequences, views): a `Set`,
  a `Dictionary` and a `String` have their own `contains`, which must not be ambiguous with it.
  An `@_arrayLike extension Sequence` gives its trait's blanket impl the same bound,
  `__K: ::rustyswift_rt::sequence::kind::ArrayLike` (`foreign_extension`). In a program the
  attribute is an error, as `@_silgen_name` is ("`@_arrayLike` is only for the standard
  library", `tests/fail/array_like_attribute.swift`); in the core it must be on an
  `extension Sequence` (`stdlib_core.rs`). The compiler's index records the extension's members
  (`Index::array_like_members`), so that inside the core a `Set`'s or a `String`'s `contains`
  call is not lowered against them (`Set.swift`'s `formIntersection` calls `other.contains($0)`).
- **`borrowing Element`.** The runtime's searches took `Q: Borrow<Element>`, so a call passes
  `x` or `&x` (`borrow x`), and the call lowering passes arguments as it passed them to the
  runtime. In the standard library's `extension Sequence`, a `borrowing` parameter now lowers to
  `impl ::core::borrow::Borrow<Element>`, and the body reads it as `&Element`
  (`let element: &Element = ::core::borrow::Borrow::borrow(&element);`). In a program, and in
  the core outside `extension Sequence`, `borrowing T` stays `&T`.
- **The loop's element.** `for e in self` in the core is given each element by value
  (`SwiftElements::ts_elems`), so it is no longer rebound through `Unref` (`ts_unref`). Through
  `Unref`'s `Option`, LLVM kept a check of each `String` element. This also helps the loops
  that moved before (§2.18): `forEach` and `firstIndex(where:)` on an Array of `String`s run
  1.3% and 1.0% fewer instructions.
- `firstIndex(of:)` and `lastIndex(of:)` stay offsets on every array-like sequence, as the
  runtime's were; an `ArraySlice` keeps its own, which return indices of its base.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. A
`-C opt-level=3` program calling each member (`n = 3000`, 300 calls each) on Arrays of `Int` and
`String`, half-open and closed ranges, an `ArraySlice`, a sequence of the program's, a generic
`S: Sequence`, and a `Set`'s and a `String`'s own `contains`, in instructions executed (callgrind),
`main` → this change:

| Function | Static | Executed | Ratio |
|---|---|---|---|
| `containsInts`, `containsSlice`, `firstIndexInts`, `lastIndexInts`, `lastIndexStrings`, `containsGeneric` | same | same | 1.000 |
| `containsStrings` | same | 84,478,384 → 83,775,876 | 0.992 |
| `firstIndexStrings` | 114 → 111 | 83,689,344 → 83,073,107 | 0.993 |
| `containsRange`, `containsClosed`, `containsCustom`, `containsSet`, `containsText` | same | (inlined into the caller) | — |
| the whole program | | 419,057,266 → 417,738,613 | 0.997 |

**Tests.** `tests/run/stdlib_core_search.swift` calls the four members on Arrays of `Int`,
`String` and a struct, a slice, ranges, a sequence of the program's, through a generic function
and the program's own `extension Sequence`, with a `Set`, a `Dictionary` and a `String` keeping
their own `contains`. Its output equals swiftc's. The runtime's unit tests lose their asserts of
the four members.

**What is left of `seq_search!`**: `starts(with:)`, `elementsEqual(_:)`,
`lexicographicallyPrecedes(_:)` and `split(separator:maxSplits:omittingEmptySubsequences:)`.

### 2.21 The comparisons with another sequence (`Sequence.swift`; #470, stage 3)

`starts(with:)`, `elementsEqual(_:)` and `lexicographicallyPrecedes(_:)` move out of
`seq_search!`, into `@_arrayLike` extensions (§2.20):

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_search!`) |
|---|---|---|
| `starts(with:)` | `while let p = pt.next() { guard let e = it.next() else { return false }; if e != p { return false } }; return true` | `starts__with` |
| `elementsEqual(_:)` | `while let e = it.next() { guard let o = ot.next() … if e != o { return false } }; return ot.next() == nil` | `elementsEqual` |
| `lexicographicallyPrecedes(_:)` (`where Element: Comparable`) | the same steps; `e < o` decides `true`, `o < e` `false`; a proper prefix precedes | `lexicographicallyPrecedes` |

Each steps through two sequences at once, so it needs iterators. Three small rules, all for the
standard library only, keep them what the runtime's were:

- **`makeIterator()`.** On the receiver, it is `SwiftElements::ts_elems(self)`, the elements by
  value (the runtime's `makeIterator()` collects them into an Array first). On a sequence
  parameter (`SeqOf`), it is `IntoIterator::into_iter(other)`, which takes the parameter (a
  `SeqRef(&other)` copied it).
- **`S: Sequence & ~Copyable`.** The runtime took any `IntoIterator` whose items are `T` or `&T`,
  such as a lazy sequence (`xs.starts(with: ys.lazy.map { … })`), which is read once and cannot
  be copied. A sequence parameter lowers to `SequenceOf<T>`, which requires `Clone` (§5.2). In the
  standard library, a parameter declared `~Copyable` (which Swift itself refuses on a `Sequence`)
  lowers to the new `SequenceOnce<T>`, `SequenceOf<T>` without `Clone`. `SeqOf` takes either.
  In a program, the old lowering stays.
- **`guard let e = it.next()`** binds an element by value, so it is not rebound through `Unref`
  (as `for e in self`, §2.20).

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. A
`-C opt-level=3` program comparing 3000-element sequences, 300 times each (instructions executed,
callgrind), `main` → this change:

| Function | Executed | Ratio |
|---|---|---|
| `eqInts`, `startsInts`, `eqGeneric` (`[Int]` and `ClosedRange`) | same | 1.000 |
| `eqStrings` | 795,347,474 → 791,742,974 | 0.995 |
| `eqRange` (an Array and a `Range`) | 7,201,800 → 3,242,100 | 0.450 |
| `startsStrings` | 327,228,493 → 328,580,293 | 1.004 |
| `startsRange` | 8,815,992 → 6,117,492 | 0.694 |
| `precInts`, `precClosed` | 22,762,751 → 16,462,751, 22,756,913 → 16,157,213 | 0.723, 0.710 |
| `precStrings` | 840,588,721 → 834,283,621 | 0.993 |

The runtime matched the pair `(it.next(), ot.next())` in one `loop`; the `while let` loop lets
LLVM unroll an `Int` comparison with a range. `starts(with:)` over `String`s runs 0.4% more: the
runtime's `all` walked the prefix with `try_fold`.

**Tests.** `tests/run/stdlib_core_search.swift` gains the three members on Arrays, ranges, a
stride, a lazy sequence, the program's sequences and structs, through generic functions and the
program's own `extension Sequence`, at each kind of end (equal, a proper prefix, empty). Its
output equals swiftc's. The runtime's unit tests lose their asserts of `starts(with:)` and
`elementsEqual(_:)`.

**What is left of `seq_search!`**: `split(separator:)` with `maxSplits` and
`omittingEmptySubsequences`.

### 2.22 `split` (`Sequence.swift`; #470, stage 3)

The last of `seq_search!`, `split(separator:)`, moves with `seq_array_like!`'s
`split(whereSeparator:)`. Each has four forms, by the arguments a call names (`maxSplits` and
`omittingEmptySubsequences` default to `Int.max` and `true` in Swift). The core declares each
form as an overload, as the runtime did, because a call to the core's `extension Sequence` is
resolved by its labels (`split__separator_maxSplits`).

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` |
|---|---|---|
| `split(separator:maxSplits:omittingEmptySubsequences:)` (`where Element: Equatable`, `@_arrayLike`) | a loop that appends each element to `piece`, or `result.append(consume piece); piece = []` at a separator | `split__separator…` (4, `seq_search!`) |
| `split(maxSplits:omittingEmptySubsequences:whereSeparator:)` (`@_arrayLike`) | the same loop, with `isSeparator(e)` | `split__…whereSeparator` (4, `seq_array_like!`) |

- The three shorter forms of each call the full one. A negative `maxSplits` stops the program
  with `Fatal error: Must take zero or more splits` (`fatalError`, `@track_caller`), at the
  program's call, as before (`tests/run/stdlib_core_split_trap.swift`).
- `consume piece` and `consume e` move the piece into the result and the element into the piece
  (without them, the implicit copies would copy both).
- **A closure parameter passed on** to another of the standard library's algorithms
  (`split(whereSeparator: isSeparator)` → `split(maxSplits:…whereSeparator: isSeparator)`) moves
  into it. A program's lowering lends it as `&mut dyn FnMut` (#129), which would make each call
  of the predicate indirect.
- The pieces stay Arrays, as the runtime's were (Swift's are `ArraySlice`s).
- `seq_search!` is now empty, and is removed. `SwiftArrayLike` expands `seq_array_like!` alone.
  `String` keeps its own `split`s, which return `String`s.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. A
`-C opt-level=3` program splitting 3000-element sequences, 300 times each (instructions executed,
callgrind), `main` → this change:

| Function | Executed | Ratio |
|---|---|---|
| `splitRange`, `splitWhereStrings` | same | 1.000 |
| `splitInts` (`split(separator: 0)`) | 101,098,032 → 101,368,932 | 1.003 |
| `splitIntsMax` (`maxSplits: 100, omittingEmptySubsequences: false`) | 57,974,276 → 59,091,776 | 1.019 |
| `splitStrings`, `splitClosedSep` | −554,100, −907,500 | 0.999, 0.972 |
| `splitWhereInts` | 211,856,460 → 212,024,460 | 1.001 |
| the whole program | 1,826,385,100 → 1,826,479,888 | 1.000 |

**Tests.** `tests/run/stdlib_core_split.swift` splits Arrays of `Int` and `String`, ranges, a slice
and the program's sequences, by an element and by a closure (and a function value), in every
form, with leading, trailing and adjacent separators, through a generic function and the
program's own `extension Sequence`. Its output equals swiftc's. The runtime's unit tests lose
their asserts of the Array forms.

**What is left of `seq_array_like!`**: `filter`, `reversed()`, `prefix(_:)`, `suffix(_:)`,
`dropFirst`, `dropLast`, `prefix(while:)`, `drop(while:)`, `chunks(ofCount:)`, `last(where:)`,
`last` and `lastIndex(where:)`.

### 2.23 Searches from the end, `prefix(while:)`, `drop(while:)`, `reversed()`, `chunks(ofCount:)` (`Sequence.swift`; #470, stage 3)

Seven members of `seq_array_like!` move into an `@_arrayLike extension Sequence`. They are loops
over `self` (or over its iterator) that build an Array or keep one element:

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_array_like!`) |
|---|---|---|
| `last` | `ts_last_element()` (the receiver's hook, §2.9) | `ts_last` |
| `last(where:)` | `for e in self { if predicate(e) { result = consume e } }` | `last__where` |
| `lastIndex(where:)` | the offset of the last match, as `firstIndex(where:)` (§2.18) | `lastIndex__where` |
| `prefix(while:)` | `for e in self { if !predicate(e) { break }; result.append(consume e) }` | `prefix__while` |
| `drop(while:)` | `while let e = it.next() { if !predicate(e) { var result = [e]; while let rest = it.next() { result.append(rest) }; return result } }; return []` | `drop__while` |
| `reversed()` | `var result = Array(self); result.reverse(); return result` | `reversed` |
| `chunks(ofCount:)` (swift-algorithms) | appends to `chunk`, which moves into the result when full | `chunks__ofCount` |

- `chunks(ofCount:)` with a count that is not positive stops the program with the runtime's
  message, at the program's call (`fatalError`, `@track_caller`;
  `tests/run/stdlib_core_chunks_trap.swift`).
- `drop(while:)` stops asking the predicate after the first element it rejects, through the
  iterator (`makeIterator()`, §2.21), not through a flag tested on each element, as the
  runtime's `skip_while` did.
- `prefix(while:)` leaves its loop by `break`, so it iterates externally. A `return result` from
  the loop would make it internal (§2.13), but the closure cannot give back the Array it captured.
- `last`, `last(where:)` and `lastIndex(where:)` stay on every array-like sequence (Swift declares
  them on `BidirectionalCollection`), as the runtime's were.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. The
algorithms allocate, so in one program the instructions they execute depend on where earlier
allocations left the heap: `prefix(while:)` over a range ran 2.1× in a program that also called
the other algorithms, and 0.89× alone. Each function was measured in a program of its own (300
calls on 3000-element sequences, callgrind, inclusive), `main` → this change:

| Function | Executed | Ratio |
|---|---|---|
| `lastInts`, `lastWhereInts`, `lastIndexWhereInts`, `reversedInts`, `reversedStrings`, `reversedRange` | same | 1.000 |
| `lastWhereStrings`, `lastIndexWhereStrings` | −6,218,100, −9,903,000 | 0.986, 0.965 |
| `prefixWhileInts`, `prefixWhileStrings`, `prefixWhileRange` | 14,714,339 → 14,699,339, 178,572,602 → 171,961,202, 13,207,739 → 11,695,439 | 0.999, 0.963, 0.886 |
| `dropWhileInts` | 12,991,439 → 13,109,199 | 1.009 |
| `dropWhileStrings` | 467,718,055 → 433,810,083 | 0.928 |
| `chunksInts`, `chunksStrings` | 144,327,738 → 95,878,029, 484,868,567 → 352,048,978 | 0.664, 0.726 |

`chunks(ofCount:)` no longer looks up the last chunk for each element (`out.last_mut()`).

**Tests.** `tests/run/stdlib_core_slices.swift` calls each member on Arrays of `Int`, `String` and
a struct, ranges, slices and the program's sequences, with a closure and a function value,
through generic functions and the program's own `extension Sequence`. Its output equals swiftc's
(on a `BidirectionalCollection` for the generic `last(where:)`, without `chunks(ofCount:)`, which
Swift's standard library does not have). The runtime's unit tests lose their asserts of the
seven members.

**What is left of `seq_array_like!`**: `filter`, `prefix(_:)`, `suffix(_:)`, `dropFirst` and
`dropLast`.

### 2.24 `prefix(_:)`, `suffix(_:)`, `dropFirst`, `dropLast`; `underestimatedCount`; arity overloads (`Sequence.swift`; #470, stage 4)

Six members of `seq_array_like!` move into an `@_arrayLike extension Sequence`, on the two
mechanisms #470 decided for them:

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` (`seq_array_like!`) |
|---|---|---|
| `prefix(_:)` | `result.append(contentsOf: rustyswift_rt.sequence.ts_prefix_iterator(makeIterator(), maxLength))` | `prefix` |
| `suffix(_:)` | `var result = Array(self)`; `result.removeFirst(result.count - maxLength)` when shorter | `suffix` |
| `dropFirst()` | `dropFirst(1)` | `dropFirst` |
| `dropFirst(_:)` | `it.next()` `k` times, then `result.append(contentsOf: it)` | `ts_dropFirst_1` |
| `dropLast()` | `ts_all_but_last()` (the receiver's hook, §2.9) | `dropLast` |
| `dropLast(_:)` | `var result = Array(self)`; `result.removeLast(min(k, result.count))` | `ts_dropLast_1` |

An Array's and a slice's own `prefix(_:)`, `suffix(_:)`, `dropFirst` and `dropLast`, which return
an `ArraySlice` (`SwiftSliceOps`), and a `String`'s, which return a `String`, are unchanged; these
are the forms of ranges, strides and other iterators, the program's sequences and a value of a
generic `S: Sequence`.

- **Arity overloads.** The call lowering names a one-argument `dropFirst` `ts_dropFirst_1`
  (`ARITY_RENAMES`). In the core, a method of an extension or a protocol's requirement now takes
  that name from its declaration (`apply_silgen_names`), unless it has its own `@_silgen_name`,
  so `dropFirst()` and `dropFirst(_:)` are both declared, as in Swift, and the overload pass
  never sees them as one name. The same rule names `rounded(_:)`, `round()` and `round(_:)`
  (`ts_rounded_1`, `ts_round`, `ts_round_1`), whose `@_silgen_name`s are removed.
- **`underestimatedCount`** is a member of the core's `extension Sequence`, as Swift has it, read
  from a new hook of the element source, `SwiftElements::ts_underestimated_count()`: the count of
  a slice, a `Set` and a `Dictionary`, the size hint of a cloneable iterator (a range's count; 0
  for an endless one such as `1...`, whose lower bound is `usize::MAX`), a `String`'s `count`
  (a `String` is a `Collection`), and 0 by default, as Swift's `Sequence` says. The default is
  not the size hint of `ts_elems()`: reading a lazy sequence or a class iterator consumes it.
  `self` in a program's `extension Sequence` asks `SequenceView`, whose collections answer their
  `count` (it was `SequenceView::underestimatedCount`, by path, which read `ts_elems()`). A value of
  a generic `S: Sequence` reads its elements from a copy (`SeqRef`), so its count takes another
  copy; that copy is made only for an Array or a range of `Copy` elements, whose iterator is
  `TrustedLen` (`SeqHint`, by specialization); otherwise it is 0. (Copying an Array of Strings for
  its count made a `prefix(_:)` that reserved it run 1.9× the instructions on a generic `S`.) `s.underestimatedCount`
  on a generic `S`, and on `self`, is a call on the view's receiver (`SeqRef(&s)`,
  `ViewRef(&*self)`), as the algorithms are; before, a generic `S` had no `underestimatedCount`.
- **Allocation.** The runtime collected `take(n)`, `skip(n)` and `ts_elems()` into an Array, with
  the exact size hint of a slice or a range, through `TrustedLen` (`extend_trusted`): one
  reservation, and LLVM writes a range's integers with vector stores and copies an Array's in one
  pass. A loop that appends one element at a time cannot do that: each `append` checks the
  capacity and may call `grow_one`, so the Array's length stays in memory and the loop is not
  vectorized. A first `prefix(_:)` that reserved `underestimatedCount` and appended in a `for` loop
  ran 5.4× (`prefixRange`), 7.5× (`prefixClosed`) and 1.13× (`genericPrefix`) the instructions;
  the reservation removed the reallocations, not the check. So `prefix(_:)` appends an iterator
  instead, the receiver's bounded to `maxLength` by a runtime adaptor,
  `rustyswift_rt.sequence.ts_prefix_iterator(_:_:)` (Rust's `Take`, which keeps `TrustedLen`); the
  core has no iterator type of its own to bound it with (Swift's is the lazy `PrefixSequence`),
  and one written in RustySwift could not be `TrustedLen` (an `unsafe` trait). The algorithm,
  its checks and its result stay in `Sequence.swift`; the adaptor is a hook like
  `ts_try_stopped`. `dropFirst(_:)` steps past the first `k` elements and appends the rest of the
  same iterator (`append(contentsOf:)` is `Vec::extend`, which reserves its size hint and copies
  a slice's or a range's elements as `collect` did). `suffix(_:)` and `dropLast(_:)` copy the
  receiver and shorten the copy, as the runtime did.
- A negative count stops the program with the runtime's message, at the program's call
  (`fatalError`, `@track_caller`; `tests/run/stdlib_core_drop_trap.swift`).
- `prefix(_:)` takes no element past the `maxLength`th (a `prefix(0)` takes none), so a prefix of
  an endless sequence (`(1...).prefix(4)`) ends, as before.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s (an Array's
`prefix` in `graph` and `wordfreq` is `SwiftSliceOps`'). Each function was measured in a program
of its own (300 calls on 3000-element sequences, keeping 1500; callgrind, inclusive), `main` →
this change:

| Function | Executed | Ratio |
|---|---|---|
| `suffixRange`, `dropLastRange`, `dropLastNRange`, `genericDropLast` | same (±1,500) | 1.000 |
| `genericSuffixStrings`, `genericDropLastStrings` | −3,596,700, −3,598,499 | 0.991, 0.991 |
| `dropFirstNRange` (`(0..<3000).dropFirst(1500)`) | 1,036,523 → 897,923 | 0.866 |
| `dropFirstNCustom` (the program's sequence) | 8,323,521 → 3,822,621 | 0.459 |
| `genericDropFirst`, `genericDropFirstStrings` | 11,957,040 → 11,049,541, 396,928,475 → 395,564,685 | 0.924, 0.997 |
| `dropFirstRange` (`dropFirst()`) | (folded into `main`) → 1,665,923 | — |
| `prefixCustom` (the program's sequence) | 6,049,224 → 3,819,321 | 0.631 |
| `prefixRange` | 1,032,621 → 898,223 | 0.870 |
| `genericPrefixStrings` | 416,601,051 → 413,898,050 | 0.994 |
| `prefixClosed` | 1,047,038 → 1,056,354 | 1.009 |
| `genericPrefix` (`S` is `[Int]`) | 12,404,339 → 12,855,835 | 1.036 |

`prefix(_:)` fills its Array as the runtime's did (see *Allocation*); on a generic `S` it reads
`S`'s elements through the view's receiver, as the other algorithms do, which costs a few percent
on an Array of `Int`s. In `main`, LLVM computed `dropFirst()` of a range in the benchmark (whose
result only `count` and `last` read) without building the Array at all: the function was folded
into its caller. The core's `dropFirst()` builds the Array, at 1.9 instructions an element (the
vectorized `extend`). Appending `skip(k)` of the iterator (a runtime `Skip` adaptor, as for
`prefix`) did not let LLVM fold it either, and ran `genericDropFirst` 1.26×, so `dropFirst(_:)`
keeps its loop; a program that drops the first element of a range and reads only the count does
not build an Array in Swift either (`dropFirst` returns a lazy `Range`), and the fold depended on
nothing using the elements.

**Tests.** `tests/run/stdlib_core_drop.swift` calls the six members on ranges, strides, an endless
range, the program's sequences, through generic functions and the program's own
`extension Sequence`, at each boundary (0, the count, past it, empty), and `underestimatedCount`
on an Array, ranges, a `Set`, a `Dictionary`, a `String`, a generic `S` and `self`. Its output
equals swiftc's. The runtime's unit test of `SequenceView::underestimatedCount` reads the hook.

**What is left of `seq_array_like!`**: `filter` (§2.25).

### 2.25 `filter` (`Sequence.swift`; #470, stage 4)

The last member of `seq_array_like!` moves into an `@_arrayLike extension Sequence`:

```swift
public func filter(_ isIncluded: (Element) -> Bool) -> [Element] {
    var result: [Element] = []
    var it = makeIterator()
    search: while let first = it.next() {
        var e = first
        while !isIncluded(e) {
            if rustyswift_rt.errors.ts_try_stopped() {
                break search
            }
            guard let next = it.next() else {
                break search
            }
            e = next
        }
        result.append(consume e)
    }
    return result
}
```

| Moved | RustySwift (`stdlib/Sequence.swift`) | Removed from `rustyswift-rt` |
|---|---|---|
| `filter(_:)` (array-like receivers) | the loop above | `ts_filter` (`seq_array_like!`) |

- **Stopping after a throw.** The runtime read `ts_until_stopped(ts_elems())`: once a throwing
  predicate's wrapper records an error, the next element is not taken. The wrapper of a throwing
  `filter` predicate answers `false` (`ts_try_pred_false`), so the check is needed on the path of
  the elements left out only, and the core makes it there. A `filter` over `1...` whose predicate
  throws ends (tested).
- **The shape of the loop.** The inner loop looks for the next element to keep, as Rust's
  `Iterator::find` inside the runtime's `Filter` adaptor did. LLVM then keeps the search tight: it
  reads the stop flag once before the search (nothing in it can set the flag) and leaves it out
  of the search loop. A single loop with the same check (`for e in self { if isIncluded(e) {
  append } else if ts_try_stopped() { break } }`) tested the flag for every element left out and
  ran 7–10% more instructions on Arrays and ranges of `Int`; with the check at the top of the
  loop, 12%.
- **No reservation.** `filter` reserves nothing, as neither Swift's `filter` nor the runtime's did
  (a `Filter` adaptor's size hint is 0): reserving `underestimatedCount` would hold memory for every
  element left out, and on an Array of `Int`s it ran 12% more instructions than the runtime.
- `filter` stays an Array on every array-like receiver. A `Set`'s, a `Dictionary`'s and a
  `String`'s own `filter` are unchanged, and so is an Array's borrowing form, `ts_filter_ref`, for
  a closure that only reads its element (`element_ref.rs`), which is what `sorting` calls.
- `seq_array_like!` is now empty, and is removed with the trait that expanded it,
  `SwiftArrayLike`. The array-like kinds (`kind::ArrayLike`) remain the bound of the core's
  `@_arrayLike` extensions.

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s: their
`filter`s are a `String`'s (`wordfreq`) and the borrowing form (`sorting`). Each function was
measured in a program of its own (300 calls on 3000-element sequences, keeping a third; callgrind,
inclusive), `main` → this change:

| Function | Executed | Ratio |
|---|---|---|
| `filterInts`, `filterIntsFn` (a function value), `filterRange`, `filterClosed` | 12,435,022 → 12,429,022, the same, 12,141,324 → 12,139,522, 16,946,426 → 16,939,528 | 1.000 |
| `filterStringsFn` (`words.filter(isLong)`) | 727,200,447 → 720,138,444 | 0.990 |
| `filterCustom` (the program's sequence) | 12,434,121 → 10,637,422 | 0.856 |
| `genericFilter`, `genericFilterStrings` (`S: Sequence`) | 20,364,233 → 19,456,134, 719,337,299 → 710,495,993 | 0.955, 0.988 |

**Tests.** `tests/run/stdlib_core_filter.swift` filters Arrays of `Int`, `String` and a struct,
a slice, ranges, a stride, the program's sequences, through a generic function and the program's
own `extension Sequence`, with a closure, a function value, a closure with side effects, and a
throwing predicate over an endless range and over the program's sequence. Its output equals
swiftc's. The runtime's unit tests lose their asserts of `ts_filter` on array-like receivers.

### 2.26 The throwing twins of the `rethrows` algorithms (`Rethrows.swift`)

A closure that throws returns a `Result`, so a `rethrows` algorithm cannot take it in place of a
plain closure without making every plain call test a `Result` per element. The core gets a second
copy of each algorithm instead: `ts_rethrows_sorted(by:)`, `ts_rethrows_reduce(_:_:)`,
`ts_rethrows_split(…whereSeparator:)`, … in `stdlib/Rethrows.swift`. Each is declared `throws`,
and its closure parameter is `throws` too. Inside `try`, a call whose closure throws is renamed to
its twin (`rethrows_twin`, `lower/expr.rs`). Any other call is lowered as before. Each twin calls
its closure in Swift's order (`sorted` uses Swift's insertion sort up to 20 elements), so the
first error is Swift's. The details are in
[decisions/rethrowing-closures.md](../decisions/rethrowing-closures.md).

| Added | RustySwift |
|---|---|
| twins of `sorted(by:)`, `sort(by:)`, `min(by:)`, `max(by:)`, `reduce`, `reduce(into:)`, `count(where:)`, `flatMap`, `prefix(while:)`, `drop(while:)`, `split(…whereSeparator:)`, `last(where:)`, `lastIndex(where:)`, `elementsEqual(_:by:)`, `starts(with:by:)`, `lexicographicallyPrecedes(_:by:)`, `partition(by:)` | `Rethrows.swift` (`extension Sequence`, `@_arrayLike extension Sequence`, `extension Array`, `extension String`) |
| plain `elementsEqual(_:by:)`, `starts(with:by:)`, `lexicographicallyPrecedes(_:by:)` | `Sequence.swift` |

**Generated code.** All 12 benchmark binaries have the same opcode sequence as `main`'s. A
program that calls each algorithm above with a plain closure 20 times over 200,000 `Int`s
(`sorted`, `sort`, `reduce`, `reduce(into:)`, `min`, `max`, `count(where:)`, `prefix(while:)`,
`drop(while:)`, `split`, `lastIndex`, `last`, `flatMap`, `elementsEqual`, `starts`,
`lexicographicallyPrecedes`, `filter`, `map`, `allSatisfy`, `firstIndex`) also has the same opcode
sequence as `main`'s (69,579 instructions), and runs in the same time (0.254 s → 0.257 s, best of
5, which is noise).

**Tests.** `tests/conformance/241_rethrowing_closures.swift` calls each algorithm with a throwing
closure, prints its result or error and the number of closure calls, and matches swiftc's output.
`tests/run/rethrows_twins.swift` covers the merge sort above 20 elements, a function or local as
the closure, nested closures, and `try?`. `tests/fail/rethrows_call_without_try.swift` checks the
diagnostic for a missing `try`.

## 3. Results

### 3.1 Gate

| Suite | Result |
|---|---|
| `tests/run.sh` | 353 passed, 0 failed |
| `cargo test -p rustyswiftc -p rustyswift-syntax -p rustyswift-rt -p rustyswift` | 296 passed, 0 failed |
| `tests/conformance/run.sh` | 233/233 |
| `tests/docs/run.sh` | 321 passed, 5 ignored |
| `tests/interop`, `modules`, `lsp`, `apps` | 12, 25, 15, 18 passed |
| `tests/stdlib/run.sh` | 522/522 probes |
| `scripts/check-rustc-api.sh` | ok (`stdlib_core.rs` uses no rustc API) |

### 3.2 Generated code

The comparison builds the same program with `origin/main`'s compiler (base) and with this one
(new):

- **`min`, `max`, `min(a, b, c, d)`, `max(a, b, c)` on `Int`, `Double` and `String`, and
  `sqrt + floor + ceil + pow`.** At `-C opt-level=3`, the whole program's assembly is identical,
  apart from `.file`/`.loc` lines. At opt-level 0, the monomorphized `min::<i64>` has the same
  21 IR instructions: the core's `Cmp(&y, &x).ts_lt()` (the lowering's comparison hook) is
  inlined to the same `icmp slt` as the runtime's `b < a`.
- **`partition(by:)`** at `-O3`: 57 instructions with 2 panic calls (new), against 63 with 3
  (base). The lowered RustySwift uses `Int` indices and the checked `self[i]`, where the Rust used
  `usize` and `hi -= 1` with an overflow check. LLVM removes the redundant checks in both, and
  the RustySwift version comes out slightly shorter.
- **Benchmark binaries.** 11 of the 12 have the same `.text` size. The exception is
  `stdlibcore`, which is 64 bytes smaller: the `partition` difference above.

### 3.3 Benchmarks

`tests/bench` binaries were built once with each compiler (`rustyswift build --release`), and
run 9 rounds interleaved (base, new, then new, base). Times are seconds. The machine was shared
with other jobs, so the minimum is the figure to compare. The medians drift up to ±12% in both
directions, which is noise.

| benchmark | base min | new min | new/base (min) | Rust min |
|---|---|---|---|---|
| actors | 0.195 | 0.186 | 0.95 | 0.101 |
| binarytrees | 1.563 | 1.561 | 1.00 | 1.422 |
| fannkuch | 1.951 | 1.893 | 0.97 | 2.156 |
| graph | 0.711 | 0.712 | 1.00 | 0.570 |
| interpolation | 0.187 | 0.187 | 1.00 | 0.154 |
| nbody | 0.753 | 0.755 | 1.00 | 0.743 |
| parser | 0.179 | 0.183 | 1.02 | 0.102 |
| seqext | 0.040 | 0.041 | 1.03 | 0.022 |
| sorting | 0.586 | 0.526 | 0.90 | 0.386 |
| spectralnorm | 0.401 | 0.382 | 0.95 | 0.381 |
| stdlibcore (new) | 0.489 | 0.492 | 1.01 | 0.478 |
| wordfreq | 0.402 | 0.399 | 0.99 | 0.189 |

All outputs are equal to the Rust baselines. No benchmark regressed. The binaries' machine
code matches, so the differences are scheduling noise.

### 3.4 Compile time

- **Building the core:** 40–60 ms, once per compiler build (5 runs: 53, 56, 54, 59, 55 ms with
  the release compiler). The rlib is 28 KB.
- **Looking it up afterwards:** one `stat`. `rustyswiftc --build-core` on a built core takes
  9 ms in total, process start included.
- **Per program:** within noise. The figures are medians of 30 interleaved runs:

| program | base | new |
|---|---|---|
| `stdlibcore.swift` (debug) | 0.101 s | 0.103 s |
| `stdlibcore.swift` (`-O`) | 0.151 s | 0.152 s |
| `stdlib_core_partition.swift` | 0.189 s | 0.187 s |
| hello world (12 runs) | 0.079 s | 0.081 s |
| `parser.swift` (12 runs) | 0.158 s | 0.154 s |

  One more extern crate's metadata is loaded, which costs little. Generic code is monomorphized
  in the program either way.
- **Building the compiler:** `build.rs` now also reruns when the compiler's sources change, to
  hash them (milliseconds). It skips recompiling the runtime when the runtime's sources are
  unchanged, so a compiler edit costs what it did before.

### 3.5 Behavior

Program output is unchanged everywhere. Two user-visible differences:

- A type error in a call of a moved function now has rustc's note "function defined here",
  pointing at the RustySwift source (`core-<key>/src/Algorithm.swift:11:13`,
  `public func min<T: Comparable>(_ x: T, _ y: T) -> T`). Before, there was no note. This is the
  Swift experience: the library's declaration is Swift.
- A generic parameter of a RustySwift function is `Clone + 'static`. `min` used to accept any
  `PartialOrd` type, including references. RustySwift code never passes a reference to `min`, so
  no test noticed. Rust code calling `rustyswift_core::min` directly would.

## 4. What moves next, and what stays in Rust

`crates/rustyswift-rt/src` is 17.9k lines. Of those, 4.8k are generated Unicode tables, and
there is one `unsafe` block (`character.rs`, `from_utf8_unchecked` on a buffer that the code
above it fills with UTF-8).

### 4.1 Stays in Rust (≈10.4k lines)

| Module | Lines | Why |
|---|---|---|
| `compare.rs` (`Cmp`, `CmpText*`/`CmpValue*`) | 320 | Autoref specialization: the method probe chooses text or value comparison by type. RustySwift has no way to write two impls that the probe orders. |
| `describe.rs` (`Describe`, `SwiftDescription`, `Mirror`) | 821 | The same priority trick for `print`/interpolation, plus `Display`/`Debug` impls over std types. |
| `promote.rs`, `unref.rs`, `element_ref.rs`, `unbox.rs`, `concat.rs`, `convert.rs`, `subscript.rs`, `errors.rs` | 1,365 | Compiler hooks. The lowering emits these paths (`::rustyswift_rt::Unref::new(x).ts_unref()`, `SubscriptGet::ts_get`), and they depend on blanket impls over `&T`, `&mut T` and `Rc<T>`, and on priority traits. |
| `class.rs`, `global.rs`, `shared_fn.rs` | 1,166 | The object model: `Rc<RefCell<…>>`, `Weak`, `dyn ClassObject`, downcasts, lazily initialized thread-local globals, shared closures. This is the plumbing that RustySwift classes are lowered *to*. |
| `task/` | 1,382 | The async executor: wakers, `Pin`, `Future` impls, `Rc<RefCell>` task state. RustySwift cannot write a `Future` impl. |
| `lazy.rs` | 221 | Lazy adaptors over iterators, with `Rc<RefCell>` state and iterator trait impls. |
| `unicode/tables.rs` | 4,819 | Generated data (`crates/rustyswift-rt/tools`). Translating it gains nothing and would slow the core's build. |
| `lib.rs`, `util.rs` | 265 | The prelude and index checks. |

### 4.2 Can move (≈7.5k lines), in rough order of readiness

| Module | Lines | Ready? | Blocker |
|---|---|---|---|
| `functions.rs` (`zip`, `stride`, `readLine`, `precondition`, `assert`, `fatalError`) | 132 | *moved* | Moved in §2.1 and §2.2, except `abs`, which stays (see §2.1). |
| `array.rs` (`append`, `insert(_:at:)`, `remove(at:)`, `removeFirst`/`Last`, `removeAll(where:)`, `reserveCapacity`, `swapAt`, `sort`) | 221 | mostly | Resizing members need `Vec`, not `[Element]`, so they cannot shadow-safely use the `[Element]` rule (§5.5). `sort` uses `sort_by` with a comparator built from `(T, T) -> Bool`; that is fine. |
| `optional.rs`, `tuple.rs`, `hasher.rs`, `labeled.rs` | 266 | mostly | `extension Optional` works. `Hasher` needs `std.hash` traits. |
| `dictionary.rs` | 203 | mostly | `Borrow` keys (§5.2); `init(grouping:by:)` is fine. |
| `random.rs` | 306 | partly | `RandomNumberGenerator` is a runtime trait that the compiler targets; `shuffle` and `randomElement` can move. |
| `set.rs` (Set algebra) | 358 | *moved* | The thirteen operations moved in §2.8, on borrowed iteration of sequence parameters. The rest of `SwiftSet` (`insert`, `remove`, `update(with:)`, …) are thin wrappers over `HashSet`. |
| `sequence.rs`, `collection.rs` (`seq_core!`, `seq_search!`, `seq_array_like!`, the `Collection` traits) | 2,233 | no | The prize. §5.4: one `extension Sequence` must be the single source for ~8 Rust receiver traits. The runtime's receivers, generic sequences' views included, now share one (§2.9, §2.12), fifteen algorithms of `seq_core!` moved (§2.13, §2.18, §2.19), and all of `seq_search!` and `seq_array_like!`, on `@_arrayLike` and `borrowing` elements (§2.20–§2.25). |
| `slice.rs` (`ArraySlice`) | 439 | later | A struct that the compiler names by path. It could be a RustySwift `public struct` once the compiler finds it in the core. |
| `numeric.rs` | 525 | partly | `isMultiple(of:)`, `quotientAndRemainder(dividingBy:)`, `isNaN`, `isZero` and the float `advanced(by:)`/`distance(to:)` moved (§2.5), then the bit counts and the integer `advanced(by:)`/`distance(to:)` (§2.6), then the floating-point protocol extension (§2.7). Then the per-type members, on protocols the core declares (§2.10): `FloatingPoint`'s (§2.11), and the integers' with `round(_:)` (§2.14). `Strideable` is the core's (§2.16). |
| `character.rs`, `string.rs`, `unicode/mod.rs`, `unicode/numeric.rs` | 2,789 | later | Ordinary code over the tables, but performance-critical (canonical equivalence, grapheme breaking). It moves after the collection algorithms, with benchmarks. The one `unsafe` can become a checked conversion. |

## 5. Language features a full move needs

Each item was hit in this pilot or in the attempts that preceded it.

1. **Generic extensions of `Range` and `ClosedRange`.** *Done.* `extension Range where Bound:
   Comparable` used to lower `Bound` as an unknown type (`E0425: cannot find type Bound`), as
   implicit generic parameters existed only for `Array`, `Set`, `Dictionary` and `Optional`.
   `Range` and `ClosedRange` now have `Bound`, constrained or fixed by the `where` clause, in
   programs and in the core. `isEmpty` on a range compares the bounds
   (`rustyswift_rt::ts_range_is_empty`), as `contains(_:)` does, so it needs only `Comparable`.
   This unblocks `clamped(to:)`, `overlaps(_:)` and `~=` (`tests/run/range_extensions.swift`).
2. **Sequence parameters that accept borrows.** *Done.* The runtime's Set algebra and `Dictionary`
   take `S: IntoIterator where S::Item: Borrow<T>`, so `a.union(b)`, `a.union([1, 2])` and
   `a.union(borrow b)` all work. Swift's `S: Sequence where S.Element == Element` used to lower to
   `Sequence<Element = T> + 'static`, which rejects `&HashSet<T>` (whose items are `&T`, and
   which is not `'static`). It now lowers to "`T` or `&T`": `S: ::rustyswift_rt::SequenceOf<T>`,
   any copyable `IntoIterator` whose items are `T`s (moved) or `&T`s (copied, `ElementOf`). The
   body sees the parameter through `SeqOf<S, T>`, a sequence of `T`s
   (`let other = SeqOf::<_, T>::new(other);`), and `S.Element` is `T`. The rule applies when `S`
   is constrained only to `Sequence`, its element is fixed, and `S` is used only as the type of
   owned parameters. Otherwise the old lowering stays, minus the `'static` bound. `some
   Sequence<T>` in a parameter is that anonymous parameter (`same_type.rs`), and
   `some Sequence<T>` elsewhere has its primary associated type. A `borrow xs` argument for a
   sequence parameter of a function the program declares is passed as
   `ts_borrowed_seq(&xs)` (`xs`'s elements, copied one at a time), so an unconstrained `S` takes
   it too (`tests/run/sequence_borrow_params.swift`). This works in the core and from programs.
   `for x in borrow s` over such a parameter reads its elements in place, so a `borrow xs`
   argument's elements are copied only where the loop keeps them (§2.8).
3. **Numeric protocols.** *Done* (`Strideable` in §2.16). `AdditiveArithmetic`,
   `Numeric`, `SignedNumeric`, `BinaryInteger`, `FixedWidthInteger`, `SignedInteger`,
   `UnsignedInteger`, `FloatingPoint` and `BinaryFloatingPoint` were already constraints (the
   runtime's `numeric_protocols` traits). They can now also be extended: `extension BinaryInteger`
   is an extension trait with the protocol as its supertrait, implemented for every
   `__N: ::rustyswift_rt::BinaryInteger`, and `Self` in it is a generic parameter of that protocol
   (literals are `ts_int_literal::<Self>(…)`). On a generic parameter or `Self`, `T.zero`,
   `T.max`, `T.min` and `T.pi` call the trait's static function, a literal argument of
   `isMultiple(of:)`, `quotientAndRemainder(dividingBy:)` and the floating-point methods has the
   receiver's type, and `truncatingRemainder(dividingBy:)` and the other float methods return it.
   `tests/run/numeric_protocol_extensions.swift` covers this. `T(x)` between two generic
   integer types and `numericCast` are done (§2.6). `Strideable` and its `Stride` are
   done too (§2.16), and a program's own types conform to it (§2.17). A program calling a core member with a `Self` parameter on a generic `T` cannot
   pass a literal, because the compiler does not read the core's interface yet (step 7).
   `stride` is written over `Strideable`, as Swift's is (`stdlib/Stride.swift`, §2.17).
   The per-type members (`magnitude`, `Self.max`, the floating-point constants,
   `squareRoot()`, `rounded()`) and `Strideable` need the same thing: a protocol whose
   requirements each type implements in the core. Swift's standard library declares
   `protocol FloatingPoint` with a `squareRoot()` requirement and implements it per type. Here
   the protocols are the runtime's traits, and the core cannot implement a runtime trait for
   `f64` (the orphan rule), while generic code reaches only the trait's methods. The fix is for
   the core to declare the protocols, so that a constraint `T: FloatingPoint` names the core's
   trait, and for the core's per-type extensions to implement it. The core now declares them
   (§2.10), and `FloatingPoint`'s requirements have moved (§2.11), then the integers' and
   `round(_:)` (§2.14).
4. **One extension, many receivers.** The runtime implements one Swift API for `[T]`, `Vec<T>`,
   `[T; N]`, `ArraySlice<T>`, `&C`, `Rc<C>` and iterators, through macros and blanket impls.
   `extension Sequence` covers the `SequenceView` types, but the compiler also calls the
   runtime's own traits by path (`SequenceView`, `SwiftSequence`, `SwiftSetSequence`, …). Moving
   the algorithms needs one Rust trait per Swift protocol that both the core and the call
   lowering use. That is a compiler refactor before it is a port. Its first stage, one element
   source for the runtime's concrete receivers, is done (§2.9), and so is the second: the views
   of generic sequences read that source too (§2.12). The core's `extension Sequence` is now
   implemented for every receiver, with the kind as a parameter of its trait, and twenty-nine
   algorithms and `split`'s eight forms are written in it (§2.13, §2.18–§2.23). An `@_arrayLike` extension is
   implemented for the array-like kinds only (§2.20).
5. **Choosing the receiver.** The core's `extension Array` is on `[Element]`, so that programs
   can shadow it. A resizing member (`append`, `insert`, `removeAll`) needs `Vec`, which brings
   back E0034 when a program declares the same member. The fix is for the compiler to rename the
   program's member when it shadows a core member (it does this for `extension String` vs
   `extension Collection` already, `shadowing_ext_name`). That needs the core's interface to be
   read (step 7 below).
6. **Implicit `Clone + 'static` on generic parameters.** The rule is right for user code, but too
   strong for library functions that Rust code may call with references (§3.5). An opt-out in
   core mode, or a `~Copyable`-style spelling, would restore the old bounds. *Done* with Swift's
   own spelling: `T: ~Copyable` drops the implicit `Clone` and `T: ~Escapable` the `'static`,
   in the core and in programs. `swap<T: ~Copyable & ~Escapable>` moved on it (§2.4).
7. **Traps.** *Done.* `fatalError`, `precondition` and index traps print Swift's message through
   `panic!`, with `#[track_caller]`. RustySwift can write `@track_caller` but cannot invoke a
   macro. `_trap(message)` (`rustyswift_rt::_trap`, `#[track_caller]`, `#[cold]`, `-> !`) stops
   the program with `message` as given, so the core writes
   `@track_caller public func fatalError(_ message: String) -> Never { _trap("Fatal error: \(message)") }`,
   and the trap is reported at the program's call (`tests/run/trap_intrinsic.swift`; the book's
   errors.md, "Traps").
8. **Variadic parameters** (`min(_:_:_:_ rest: T...)`). The compiler lowers fixed arities
   (`FREE_ARITY_RENAMES`) instead. `@_silgen_name` binds them, but `min(a, b, c, d, e)` is still
   unsupported, here and before.
9. **Exporting public extensions of foreign types from libraries.** This is done for the core
   only (`pub` `__CoreExt_` traits). Ordinary libraries still do not export them
   ([modules.md](../../book/reference/modules.md#what-is-not-there-yet)). The same change, plus
   the interface, would serve both.
10. **Compiler hooks** (§4.1) need Rust features RustySwift does not have (impl priority,
    blanket impls over references, `Future`). They stay in Rust by design, not as a gap.

## 6. Migration plan

Each step is one PR with the gate, an interleaved benchmark run against `main`, and a codegen
comparison of the moved functions, as in section 3.

1. **This pilot.** The mechanism, plus free functions and one `Array` method.
2. **Free functions.** *Done* (§2.1): `readLine`, `fatalError`, `precondition`, `assert` and
   `stride` moved, on `_trap` (§5.7) and the numeric protocols (§5.3). `zip` moved with step 7
   (§2.2); `abs` stays. `swap` moved once §5.6 was done (§2.4).
3. **Numeric protocols (§5.3).** Then `abs` and the integer and float members of
   `numeric.rs`, as `extension BinaryInteger` / `FloatingPoint`. *Started* (§2.5–§2.7): the
   members written with the protocols' operators moved, then `numericCast`, the bit counts and
   the integer strides, then the floating-point protocol extension (§2.7). The per-type members
   moved once the core declared the protocols (§2.10, §2.11, §2.14), and `Strideable` is the
   core's (§2.16), with `stride` over it and a program's types conforming (§2.17).
4. **Range extensions (§5.1).** Then `clamped(to:)`, `overlaps`, `~=`.
5. **`Array` and `Optional` members (§5.5).** Move the non-resizing ones first (`swapAt`,
   `sort(by:)`). The resizing ones follow once programs' members are renamed when they shadow.
6. **Borrowing sequence parameters (§5.2).** Then the `Set` algebra and the `Dictionary`
   initializers. *The `Set` algebra moved* (§2.8), on `for x in borrow s` over sequence
   parameters. The `Dictionary` initializers remain.
7. **Read the core's interface in the compiler.** *Done for free functions* (§2.2). Load `librustyswift_core.rustyswiftmodule` like
   an `import`. The labels, return types and `throws` of core functions then come from the
   source instead of `tyenv.rs` tables, and shadowing renames (§5.5) become possible.
8. **The collection algorithms (§5.4).** Unify the receiver traits (the runtime's receivers
   share one element source, §2.9, and sequence views are one more kind of receiver, §2.12), then move `seq_core!` (*begun*, §2.13, §2.18, §2.19),
   `seq_search!` (*done*, §2.20–§2.22) and `seq_array_like!` (*done*, §2.22–§2.25) into `extension Sequence`/`Collection`, one macro at a
   time. Benchmark `sorting`, `seqext` and `wordfreq` at each step.
9. **`String` and `Character`** on top of the Rust Unicode tables, with the string benchmarks.
10. **What stays.** The hooks, the object model, the executor and the tables (§4.1) remain the
    Rust runtime. By then it is a small, `unsafe`-free (but for one block) layer, like the C++
    and runtime parts under Swift's own Swift-written standard library.

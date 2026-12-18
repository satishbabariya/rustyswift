# Conformance corpus

`NNN_topic.swift` is a program that is also valid Swift, and `NNN_topic.out` is the output real
Swift prints for it. Together they check that RustySwift gives a Swift program Swift's results
(issue #5). Programs use only Swift syntax; the ownership spellings RustySwift documents (`copy x`,
`borrowing`, `borrow`, `consume`) are the only additions, and the Swift checks below remove them.

Two scripts read the corpus:

| script | compiler | checks | in the gate |
|---|---|---|---|
| `run.sh [-v] [filter]` | `rustyswiftc` | the program's stdout equals its `.out` | yes (CI `test` job) |
| `swift-verify.sh [-v] [filter]` | real `swiftc` | the `.out` is what Swift prints | optional (CI `swift-verify` job) |

## `run.sh`

Compiles each program with `target/debug/rustyswiftc`, runs it and diffs its stdout with the `.out`.

- A program must compile without warnings unless it contains the line `// expect-warning`
  (Swift warns about it too).
- A program containing `// expect-trap` must stop with a runtime trap; only the output printed
  before the trap is compared.
- `xfail.txt` lists known failures, `<name> #<issue> <reason>`. A listed program that passes is an
  `XPASS` (an error with `STRICT_XPASS=1`), so the entry can be removed.

`tests/implicit_copies/run.sh` (run by `tests/run.sh`) compiles the same programs with their
ownership spellings stripped (`tests/implicit_copies/strip.py`), in the default mode.

## Verified against Swift: `swift-verify.sh`

`swift-verify.sh` makes the `.out` files Swift's output in fact, not only by intent. It compiles
every program with real `swiftc`, as plain Swift (the `strip.py` form: no `copy`, `borrowing`,
`borrow`), runs it, and compares its stdout with the `.out`. It also checks every standard-library
probe in `tests/stdlib/probes` (each probe's code against the text after its `---`). A program
with `@main` is compiled with `-parse-as-library`; `-lm` is linked for `sqrt`/`round`.

Each program lands in one of three groups:

- **matches Swift**: Swift prints the expected output.
- **differs from Swift**: the diff is shown. Either RustySwift is wrong (fix the compiler or
  runtime, with a test in `tests/run`), the expected output is wrong (fix the `.out`, then check
  that RustySwift prints the new text), or the difference is an intended deviation documented in
  `docs/book/differences-from-swift.md`, listed in `swift-allow.txt`.
- **does not compile as Swift**: shown with a reason category. A RustySwift-only feature found in
  the source (`@rust`, a Rust attribute or import, a Rust path such as `std.cmp.max`, `[bytes:]`,
  `format:`, `borrow x`, a `'x'` character literal, a Rust method such as `.len()`) explains it;
  otherwise the category is swiftc's first error, and the program is fixed to be valid Swift.

`swift-allow.txt` lists the allowed differences, `<program or "Area | member"> -- <reason>`. The
run fails on a difference or a swiftc error that is neither listed nor a RustySwift-only feature,
and on a listed program that matches Swift again (`STALE`: remove the entry).

The script uses `$SWIFTC`, else `swiftc` on `PATH`. Without either it prints a note and exits 0,
so the normal gate needs no Swift toolchain. Build products go to `target/swift-verify`.

```
SWIFTC=/opt/swift/usr/bin/swiftc tests/conformance/swift-verify.sh
```

The CI job `swift-verify` (`.github/workflows/ci.yml`) installs Swift 6.4.4 for Ubuntu 24.04
from download.swift.org, verifies its signature with the keys at swift.org/keys/all-keys.asc,
and runs it. It is a separate job with `continue-on-error`, so the `test`
job does not depend on it.

**Results with Swift 6.4.4** (December 2026): all 233 conformance programs match Swift; 519 of
the 522 stdlib probes match, and the other 3 are allowed (`split` returns Arrays, not
ArraySlices). The first run found two programs that were not valid Swift (a typed `do` whose
catch patterns covered every case but had no catch-all; `zip(a, b).count`, which Swift does not
have) and three probes that printed an ArraySlice inside an Array as `[…]` where Swift prints
`ArraySlice([…])`. The programs were fixed, as were the compiler and runtime bugs they exposed (#457, #461).

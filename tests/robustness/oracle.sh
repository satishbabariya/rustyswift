#!/usr/bin/env bash
# Diagnostics parity sweep: the mutants of tests/robustness/mutate.sh, each also type-checked by
# Swift's compiler (`swiftc -emit-sil -swift-version 6`: type checking and the flow diagnostics
# that run on SIL, a missing `return` or a read before initialization). Mutants of a seed program
# that either compiler rejects unmutated are skipped. Each compared mutant is classed:
#   agree     both accept, or both reject with the first error at the same line and column;
#   gap       swiftc accepts and rustyswiftc rejects (a semantic gap);
#   lenient   rustyswiftc accepts and swiftc rejects;
#   rusty     both reject and rustyswiftc's diagnostics read like Rust's (prose that says
#             "trait", "impl", "crate", …, or code in Rust's spelling: `todo!()`, `&mut `, `i64`);
#   position  both reject, in Swift's words, with the first error at another line or column.
# The classes are counted, each class's signatures (the first error with names and numbers
# erased) are printed with their counts, and ORACLE_EXAMPLES mutants of each (default 1) are
# written to ORACLE_OUT (default tests/robustness/out), with both compilers' output. Exits 1 only for the findings of
# mutate.sh (ice, leak, hang): the classes are a measure, not a pass/fail gate.
#
# Every mutant is a function of (seed, iteration) and the corpus, so a run is reproducible. With
# the defaults, on the corpus of the diagnostics parity rounds: 4251 compared (1749 skipped),
# 3204 agree, 22 gap, 20 lenient, 9 rusty, 996 position (before round 2's fixes: 2894 agree,
# 47 gap, 20 lenient, 42 rusty, 1248 position; before round 1's, with `-typecheck`: 4283
# compared, 2652 agree, 76 gap, 49 lenient, 276 rusty, 1230 position). About 25 minutes on 4
# cores.
#
# Usage: tests/robustness/oracle.sh
#   ORACLE_SWIFTC=path  Swift's compiler (default /opt/swift/usr/bin/swiftc, or `swiftc` on PATH)
#   ORACLE_EXAMPLES=N   mutants written per signature (default 1)
#   MUTATE_SEED=S, MUTATE_EXECS=N, MUTATE_JOBS=N, MUTATE_TIME=S, RUSTYSWIFTC=path: as mutate.sh
set -u
cd "$(dirname "$0")/../.."
swiftc="${ORACLE_SWIFTC:-/opt/swift/usr/bin/swiftc}"
[[ -x "$swiftc" ]] || swiftc="$(command -v swiftc)" || { echo "oracle.sh: no swiftc (set ORACLE_SWIFTC)" >&2; exit 2; }
cargo build -q -p rustyswiftc -p rustyswift-fuzz || exit 1
out="${ORACLE_OUT:-tests/robustness/out}"
rm -rf "$out"
jobs=()
[[ -n "${MUTATE_JOBS:-}" ]] && jobs=(--jobs "$MUTATE_JOBS")
[[ -n "${ORACLE_EXAMPLES:-}" ]] && jobs+=(--examples "$ORACLE_EXAMPLES")
target/debug/rustyswift-fuzz mutate \
  --rustyswiftc "${RUSTYSWIFTC:-target/debug/rustyswiftc}" --oracle "$swiftc" \
  --seed "${MUTATE_SEED:-2}" --execs "${MUTATE_EXECS:-6000}" --time "${MUTATE_TIME:-60}" "${jobs[@]}" \
  --corpus tests/run --corpus tests/conformance --corpus tests/apps \
  --out "$out"

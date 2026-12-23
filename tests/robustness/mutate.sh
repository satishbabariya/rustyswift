#!/usr/bin/env bash
# Mutation sweep: `rustyswift-fuzz mutate` takes the programs of tests/run, tests/conformance and
# tests/apps, applies one or two structured edits to each mutant (delete or swap tokens; delete,
# swap or duplicate statements; swap types, identifiers or literals) and compiles the result.
# An invalid program must end in a Swift-style diagnostic. A run counts:
#   ice   rustyswiftc or rustc panicked or crashed (a rustc-ice-*.txt file is deleted);
#   leak  a rustc error that names the lowering's generated code (`ts_…`, `__…`,
#         `rustyswift_rt::…`) instead of the Swift program;
#   hang  no result within MUTATE_TIME seconds.
# Each finding's signature is printed with its count, and one mutant of each is written to
# MUTATE_OUT (default tests/robustness/out). Exits 1 when there is any finding.
#
# Every mutant is a function of (seed, iteration) and the corpus, so a run is reproducible. With
# the defaults: 6000 mutants, 0 ice, 0 leak, 0 hang (before the robustness round's fixes, the same
# mutants gave 41 leaks of 38 kinds).
#
# Usage: tests/robustness/mutate.sh
#   MUTATE_SEED=S   seed (default 2)
#   MUTATE_EXECS=N  mutants (default 6000; about 25 minutes on 4 cores)
#   MUTATE_JOBS=N   parallel compiles (default: one per CPU)
#   MUTATE_TIME=S   per-program time limit in seconds (default 60)
#   RUSTYSWIFTC=path  compiler to test (default: target/debug/rustyswiftc, built first)
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc -p rustyswift-fuzz || exit 1
out="${MUTATE_OUT:-tests/robustness/out}"
rm -rf "$out"
jobs=()
[[ -n "${MUTATE_JOBS:-}" ]] && jobs=(--jobs "$MUTATE_JOBS")
target/debug/rustyswift-fuzz mutate \
  --rustyswiftc "${RUSTYSWIFTC:-target/debug/rustyswiftc}" \
  --seed "${MUTATE_SEED:-2}" --execs "${MUTATE_EXECS:-6000}" --time "${MUTATE_TIME:-60}" "${jobs[@]}" \
  --corpus tests/run --corpus tests/conformance --corpus tests/apps \
  --out "$out"

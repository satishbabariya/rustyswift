#!/usr/bin/env bash
# Benchmarks: each tests/bench/<name>.swift has a hand-written Rust baseline <name>.rs. Both are
# built with optimizations (`rustyswift build --release`, `rustc -O`), run, and their outputs must be
# equal. Prints the best of N runs (default 3) of each and the rustyswift/Rust ratio.
#
# Not part of the gate: it takes about a minute and timings are noisy.
#
# Usage: tests/bench/run.sh [name-filter] [runs]
set -u
cd "$(dirname "$0")/../.."
cargo build -q --release -p rustyswiftc -p rustyswift || exit 1
RUSTYSWIFT=$PWD/target/release/rustyswift
OUT=$PWD/tests/bench/out
rm -rf "$OUT"; mkdir -p "$OUT"
filter="${1:-}"
runs="${2:-3}"
fail=0

# best wall time of $runs runs of "$@", in seconds; the program's stdout goes to $OUT/last
best() {
  local b=""
  for _ in $(seq "$runs"); do
    local t0 t1
    t0=$(date +%s.%N)
    "$@" > "$OUT/last" || return 1
    t1=$(date +%s.%N)
    b=$(awk -v a="$t0" -v c="$t1" -v b="$b" 'BEGIN { t = c - a; if (b == "" || t < b) b = t; printf "%.3f", b }')
  done
  echo "$b"
}

printf '%-14s %9s %9s %7s\n' benchmark rustyswift_s rust_s ratio | tee "$OUT/table.txt"
for src in tests/bench/*.swift; do
  name=$(basename "$src" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  if ! "$RUSTYSWIFT" build --release -o "$OUT/${name}_ts" "$src" > "$OUT/$name.build" 2>&1; then
    echo "FAIL (rustyswift build) $name"; sed 's/^/    /' "$OUT/$name.build" | tail -20; fail=1; continue
  fi
  if ! rustc --edition 2021 -O -o "$OUT/${name}_rs" "tests/bench/$name.rs" > "$OUT/$name.rsbuild" 2>&1; then
    echo "FAIL (rustc) $name"; sed 's/^/    /' "$OUT/$name.rsbuild" | tail -20; fail=1; continue
  fi
  ts=$(best "$OUT/${name}_ts") || { echo "FAIL (rustyswift run) $name"; fail=1; continue; }
  cp "$OUT/last" "$OUT/$name.ts.out"
  rs=$(best "$OUT/${name}_rs") || { echo "FAIL (rust run) $name"; fail=1; continue; }
  cp "$OUT/last" "$OUT/$name.rs.out"
  if ! diff -u "$OUT/$name.rs.out" "$OUT/$name.ts.out" > "$OUT/$name.diff"; then
    echo "FAIL (outputs differ) $name"; head -20 "$OUT/$name.diff"; fail=1; continue
  fi
  ratio=$(awk -v a="$ts" -v b="$rs" 'BEGIN { printf "%.2f", (b > 0 ? a / b : 0) }')
  printf '%-14s %9s %9s %7s\n' "$name" "$ts" "$rs" "$ratio" | tee -a "$OUT/table.txt"
done
exit $fail

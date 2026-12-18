#!/usr/bin/env bash
# Compile-time scaling: generate multi-file modules of growing size (tests/bench/scale_gen.py,
# about 310 lines per file) and report the compile time and peak memory of each, with the
# frontend's own passes (`-Z time-passes` prints `rustyswift_*` lines).
#
# Usage: tests/bench/scale.sh [files…]   (default: 10 30 100 300)
# A module twice as large should take about twice as long; a quadratic pass shows up as a
# ratio well above the size ratio between rows.
set -eu
cd "$(dirname "$0")/../.."
cargo build -q --release -p rustyswiftc
RUSTYSWIFTC=$PWD/target/release/rustyswiftc
OUT=$PWD/tests/bench/out/scale
mkdir -p "$OUT"
sizes=("$@"); [[ ${#sizes[@]} == 0 ]] && sizes=(10 30 100 300)
printf '%-6s %-8s %-9s %-8s %s\n' files lines seconds peak_MB slowest_frontend_pass
for n in "${sizes[@]}"; do
  dir=$OUT/p$n
  rm -rf "$dir"; python3 tests/bench/scale_gen.py "$dir" "$n"
  lines=$(cat "$dir"/*.swift | wc -l)
  start=$(date +%s.%N)
  "$RUSTYSWIFTC" "$dir" -o "$OUT/p$n.bin" -Z time-passes > "$OUT/p$n.passes" 2>&1 || { cat "$OUT/p$n.passes"; exit 1; }
  end=$(date +%s.%N)
  peak=$(grep -oP 'rss: +\d+MB -> +\K\d+' "$OUT/p$n.passes" | sort -n | tail -1)
  slow=$(grep rustyswift_ "$OUT/p$n.passes" | sort -k2 -n -r | head -1 | awk '{print $NF" "$2"s"}')
  printf '%-6s %-8s %-9.1f %-8s %s\n' "$n" "$lines" "$(echo "$end - $start" | bc)" "$peak" "$slow"
  "$OUT/p$n.bin" > /dev/null
done

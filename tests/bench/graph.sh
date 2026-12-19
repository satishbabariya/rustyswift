#!/usr/bin/env bash
# Package-graph build: `npkgs` library packages of `nfiles` synthetic files each
# (tests/bench/graph_gen.py; package k depends on k-1, k-2 and k/2) and an App on top, built
# with `rustyswift build`. Reports the clean build, a no-op rebuild, and rebuilds after
# changing the bottom package's implementation and a mid-graph package's.
#
# Usage: tests/bench/graph.sh [npkgs] [nfiles]   (default: 20 4, about 25k lines)
set -eu
cd "$(dirname "$0")/../.."
n=${1:-20}; files=${2:-4}
cargo build -q --release -p rustyswiftc -p rustyswift
RS=$PWD/target/release/rustyswift
OUT=$PWD/tests/bench/out/graph
rm -rf "$OUT"; python3 tests/bench/graph_gen.py "$OUT" "$n" "$files"
lines=$(cat "$OUT"/*/src/*.swift | wc -l)
build() { # label: time and peak memory (MiB) of `rustyswift build` in App
  local start end peak
  start=$(date +%s.%N)
  peak=$(cd "$OUT/App" && python3 -c 'import resource, subprocess, sys
r = subprocess.run(sys.argv[1:], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
if r.returncode: sys.stderr.write(r.stderr.decode()); sys.exit(r.returncode)
print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024)' "$RS" build)
  end=$(date +%s.%N)
  printf '%-34s %-9.1f %s\n' "$1" "$(echo "$end - $start" | bc)" "$peak"
}
echo "---- $n packages x $files files, $lines lines"
printf '%-34s %-9s %s\n' build seconds peak_MB
build "clean"
build "no-op"
# (an implementation change: a statement in a function body, the signatures unchanged)
edit() { sed -i "s/^    runs0 += 1$/    runs0 += 2/" "$OUT/P$1/src/f0.swift"; grep -q "^    runs0 += 2$" "$OUT/P$1/src/f0.swift"; }
edit 0; build "P0 implementation changed"
m=$((n / 2)); edit "$m"; build "P$m implementation changed"
"$OUT/App/.build/debug/App" > /dev/null

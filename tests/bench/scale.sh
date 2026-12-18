#!/usr/bin/env bash
# Compile-time scaling: generate multi-file modules of growing size (tests/bench/scale_gen.py,
# about 310 lines per file) and report the compile time and peak memory of each, with the
# frontend's own passes (`-Z time-passes` prints `rustyswift_*` lines).
#
# Usage: tests/bench/scale.sh [files…]   (default: 10 30 100 300)
#        tests/bench/scale.sh --check     (40 and 160 files; fails when the 4x larger module takes
#                                          more than 6x the time or memory: a superlinear pass)
# A module twice as large should take about twice as long; a quadratic pass shows up as a
# ratio well above the size ratio between rows.
set -eu
cd "$(dirname "$0")/../.."
cargo build -q --release -p rustyswiftc
RUSTYSWIFTC=$PWD/target/release/rustyswiftc
OUT=$PWD/tests/bench/out/scale
mkdir -p "$OUT"
check=0
if [[ "${1:-}" == --check ]]; then check=1; shift; set -- 40 160; fi
sizes=("$@"); [[ ${#sizes[@]} == 0 ]] && sizes=(10 30 100 300)
times=(); peaks=()
printf '%-6s %-8s %-9s %-8s %s\n' files lines seconds peak_MB slowest_frontend_pass
for n in "${sizes[@]}"; do
  dir=$OUT/p$n
  rm -rf "$dir"; python3 tests/bench/scale_gen.py "$dir" "$n"
  lines=$(cat "$dir"/*.swift | wc -l)
  start=$(date +%s.%N)
  # the process's peak resident memory (MiB), not the largest checkpoint of -Z time-passes
  peak=$(python3 -c 'import resource, subprocess, sys
r = subprocess.run(sys.argv[2:], stdout=open(sys.argv[1], "w"), stderr=subprocess.STDOUT)
print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024)
sys.exit(r.returncode)' "$OUT/p$n.passes" "$RUSTYSWIFTC" "$dir" -o "$OUT/p$n.bin" -Z time-passes) || { cat "$OUT/p$n.passes"; exit 1; }
  end=$(date +%s.%N)
  slow=$(grep rustyswift_ "$OUT/p$n.passes" | sort -k2 -n -r | head -1 | awk '{sub(";","",$2); print $NF" "$2"s"}')
  printf '%-6s %-8s %-9.1f %-8s %s\n' "$n" "$lines" "$(echo "$end - $start" | bc)" "$peak" "$slow"
  "$OUT/p$n.bin" > /dev/null
  times+=("$(echo "$end - $start" | bc)"); peaks+=("$peak")
done
if [[ $check == 1 ]]; then
  t=$(echo "${times[1]} / ${times[0]}" | bc -l); m=$(echo "${peaks[1]} / ${peaks[0]}" | bc -l)
  printf -- '---- scale: 4x the code took %.1fx the time and %.1fx the memory\n' "$t" "$m"
  if (( $(echo "$t > 6 || $m > 6" | bc) )); then echo "FAIL: superlinear compile time or memory"; exit 1; fi
  # the frontend's own passes, each alone: a quadratic pass shows here long before it
  # dominates the total (rustc's passes are most of the time at these sizes)
  for pass in rustyswift_parse rustyswift_lower; do
    a=$(awk -v p="$pass" '$NF == p {sub(";","",$2); print $2}' "$OUT/p40.passes")
    b=$(awk -v p="$pass" '$NF == p {sub(";","",$2); print $2}' "$OUT/p160.passes")
    r=$(echo "$b / ($a + 0.05)" | bc -l)
    printf -- '---- %s: %.2fs -> %.2fs (%.1fx)\n' "$pass" "$a" "$b" "$r"
    if (( $(echo "$r > 7" | bc) )); then echo "FAIL: superlinear $pass"; exit 1; fi
  done
fi

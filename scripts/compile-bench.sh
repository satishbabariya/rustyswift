#!/usr/bin/env bash
# Compile-time benchmark: the wall time and peak memory of building the apps of tests/apps (each
# from scratch with `rustyswift build`, then again after an edit to one source file, which the
# incremental cache serves) and of compiling the benchmark programs of tests/bench with
# `rustyswiftc`, split into phases from `-Z time-passes`:
#   parse     rustyswiftc's lexer and parser (`rustyswift_parse`)
#   lower     rustyswiftc's own passes after parsing (`rustyswift_*`): desugaring, the index,
#             lowering to Rust's AST
#   analysis  rustc's expansion, name resolution, type checking, borrow checking and lints
#   codegen   the rest of the compiler process: monomorphization, LLVM, linking, the
#             incremental cache
# `wall` is the whole command's; a package build runs one compiler process per package, some in
# parallel, and its phases are their sums and its RSS the largest process's peak.
#
# Usage: scripts/compile-bench.sh [-n RUNS] [name-filter]
#   -n RUNS   build each program RUNS times and report the fastest wall time (default 3)
#   RUSTYSWIFT_BIN=dir   use dir/rustyswift and dir/rustyswiftc (default: a release build of this
#                        checkout, as `scripts/install.sh` installs)
#   BENCH_OUT=dir        where the per-process logs go (default target/compile-bench)
# Prints one row per program and the totals.
set -u
cd "$(dirname "$0")/.."
runs=3
if [[ "${1:-}" == "-n" ]]; then runs=$2; shift 2; fi
filter="${1:-}"
if [[ -z "${RUSTYSWIFT_BIN:-}" ]]; then
  cargo build -q --release -p rustyswiftc -p rustyswift || exit 1
  RUSTYSWIFT_BIN=$PWD/target/release
fi
bin=$(cd "$RUSTYSWIFT_BIN" && pwd)
out=${BENCH_OUT:-$PWD/target/compile-bench}
rm -rf "$out"; mkdir -p "$out"
# the core library is built once, on first use, and cached: build it now, outside the timings
"$bin/rustyswiftc" --build-core > /dev/null || exit 1

# rustyswiftc behind a wrapper that adds `-Z time-passes` and logs each process's time lines,
# wall time and peak RSS (one JSON line per process)
cat > "$out/wrap.py" <<'EOF'
import json, os, resource, subprocess, sys, time
real, log = os.environ["CB_REAL"], os.environ["CB_LOG"]
args = sys.argv[1:]
if any(a in args for a in ("--build-core", "--rustyswift-core", "--version", "-vV", "--print")):
    os.execv(real, [real] + args)
t0 = time.monotonic()
p = subprocess.run([real] + args + ["-Z", "time-passes"], stdin=subprocess.DEVNULL, capture_output=True, text=True)
wall = time.monotonic() - t0
rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024
passes, rest = [], []
for line in p.stderr.splitlines():
    if line.startswith("time:"):
        w = line.split()
        passes.append([w[-1], float(w[1].rstrip(";"))])
    else:
        rest.append(line)
with open(log, "a") as f:
    f.write(json.dumps({"wall": wall, "rss_mb": rss, "passes": passes}) + "\n")
sys.stdout.write(p.stdout)
sys.stderr.write("".join(l + "\n" for l in rest))
sys.exit(p.returncode)
EOF
cat > "$out/wrap.sh" <<EOF
#!/bin/sh
exec python3 "$out/wrap.py" "\$@"
EOF
chmod +x "$out/wrap.sh"
export CB_REAL="$bin/rustyswiftc"

# Sum one run's processes into: wall parse lower analysis codegen rss
cat > "$out/sum.py" <<'EOF'
import json, sys
ANALYSIS = {"expand_crate", "resolve_crate", "complete_gated_feature_checking", "misc_checking_1", "coherence_checking",
            "type_check_crate", "MIR_checking", "privacy_checking_modules", "lint_checking", "misc_checking_3"}
wall = parse = lower = analysis = 0.0
rss = 0
for line in open(sys.argv[1]):
    d = json.loads(line)
    t = {}
    for name, secs in d["passes"]:
        t[name] = t.get(name, 0.0) + secs
    p = t.get("rustyswift_parse", 0.0)
    lo = sum(v for k, v in t.items() if k.startswith("rustyswift_") and k != "rustyswift_parse")
    a = sum(v for k, v in t.items() if k in ANALYSIS)
    wall += d["wall"]; parse += p; lower += lo; analysis += a
    rss = max(rss, d["rss_mb"])
print(f"{parse:.3f} {lower:.3f} {analysis:.3f} {max(wall - parse - lower - analysis, 0):.3f} {rss}")
EOF

# fastest of `runs` runs of "$@" (logging to $log): prints the summed row of that run
measure() {
  local log=$1; shift
  local best="" bestw=""
  for ((i = 0; i < runs; i++)); do
    rm -f "$log"; : > "$log"
    [[ -n "${prepare:-}" ]] && eval "$prepare"
    local t0 t1; t0=$(date +%s.%N)
    CB_LOG="$log" "$@" > "$log.out" 2>&1 || { echo "FAILED: $* (see $log.out)" >&2; return 1; }
    t1=$(date +%s.%N)
    local row; row="$(awk -v a="$t0" -v b="$t1" 'BEGIN { printf "%.3f", b - a }') $(python3 "$out/sum.py" "$log")"
    local w=${row%% *}
    if [[ -z "$bestw" ]] || awk -v a="$w" -v b="$bestw" 'BEGIN { exit !(a < b) }'; then best=$row; bestw=$w; fi
  done
  echo "$best"
}

table="$out/table.txt"
printf '%-24s %6s %8s %7s %7s %9s %8s %7s\n' program lines wall_s parse_s lower_s analysis_s codegen_s rss_mb > "$table"
row() { printf '%-24s %6s %8s %7s %7s %9s %8s %7s\n' "$1" "$2" $3 >> "$table"; }

for d in "$PWD"/tests/apps/*/; do
  d=${d%/}
  name=$(basename "$d")
  [[ -f "$d/expected.out" ]] || continue
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  dirs=("$d")
  while read -r dep; do dirs+=("$d/$dep"); done < <(grep -oP 'path\s*=\s*"\K[^"]+' "$d/rustyswift.toml")
  lines=$(cat $(for x in "${dirs[@]}"; do ls "$x"/src/*.swift; done) | wc -l)
  main=$(ls "$d"/src/*.swift | head -1)
  # from scratch: no build directory, for the app and the library packages it depends on
  prepare="for x in ${dirs[*]}; do rm -rf \$x/.build; done"
  r=$(cd "$d" && RUSTYSWIFTC="$out/wrap.sh" measure "$out/$name.clean" "$bin/rustyswift" build) || exit 1
  row "$name" "$lines" "$r"
  # rebuilt after an edit to one file of the app (incremental): a comment line added past the
  # middle of the file, or taken out again, which moves the code after it
  cp "$main" "$out/orig.swift"
  # (before the first declaration at the margin past the middle: never inside a string literal)
  half=$(awk -v h="$(( $(wc -l < "$main") / 2 ))" 'NR > h && /^(func|struct|class|final|enum|extension|protocol|public|private|let|var) / { print NR; exit }' "$main")
  half=${half:-$(wc -l < "$main")}
  prepare="if cmp -s $main $out/orig.swift; then sed -i '${half}i // compile-bench edit' $main; else cp $out/orig.swift $main; fi"
  r=$(cd "$d" && RUSTYSWIFTC="$out/wrap.sh" measure "$out/$name.incr" "$bin/rustyswift" build)
  ok=$?
  cp "$out/orig.swift" "$main"
  [[ $ok == 0 ]] || exit 1
  row "$name (incremental)" "$lines" "$r"
  prepare=""
done
for f in tests/bench/*.swift; do
  name=bench/$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  lines=$(wc -l < "$f")
  r=$(measure "$out/$(basename "$f").log" "$out/wrap.sh" "$f" -g -o "$out/a.out") || exit 1
  row "$name" "$lines" "$r"
done

# totals: from scratch, incremental, the benchmark programs
awk 'NR == 1 { print; next }
     { print
       k = ($2 == "(incremental)") ? "incremental" : ($1 ~ /^bench\//) ? "bench" : "apps"
       o = ($2 == "(incremental)") ? 1 : 0
       n[k]++; for (i = 3 + o; i <= 7 + o; i++) s[k, i - o] += $i; if ($(8 + o) > m[k]) m[k] = $(8 + o) }
     END { for (k in n) printf "%-24s %6s %8.2f %7.2f %7.2f %9.2f %8.2f %7s\n", "TOTAL " k " (" n[k] ")", "", s[k,3], s[k,4], s[k,5], s[k,6], s[k,7], m[k] }' "$table"

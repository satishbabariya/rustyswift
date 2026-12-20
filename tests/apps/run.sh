#!/usr/bin/env bash
# Larger programs (300–800 lines each): tests/apps/<name>/ is a rustyswift package (rustyswift.toml,
# sources in src/, several files, often a library package next to it). A package with an
# `expected.out` is an app: it is built from scratch with `rustyswift build`, run, and its stdout must
# equal `expected.out`. A package without one is a library that apps depend on. An app runs in its
# own directory (so it can read input files kept next to it), with the words of its `args` file,
# if it has one, as command-line arguments, and its `stdin` file, if it has one, as standard input
# (otherwise standard input is empty).
#
# Prints a table of build (compile) time and run time per app.
#
# Usage: tests/apps/run.sh [name-filter]
set -u
cd "$(dirname "$0")/../.."
cargo build -q --workspace || exit 1
ROOT=$PWD
RUSTYSWIFT=$ROOT/target/debug/rustyswift
OUT=$ROOT/tests/apps/out
rm -rf "$OUT"; mkdir -p "$OUT"
filter="${1:-}"
pass=0; fail=0; failed=()
now() { date +%s.%N; }
secs() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", b - a }'; }

rm -rf tests/apps/*/.build
printf '%-14s %6s %6s %10s %8s\n' app lines files build_s run_s > "$OUT/table.txt"
for d in tests/apps/*/; do
  name=$(basename "$d")
  [[ -f "$d/expected.out" ]] || continue
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  log="$OUT/$name"
  t0=$(now)
  if ! (cd "$d" && "$RUSTYSWIFT" build) > "$log.build" 2>&1; then
    echo "FAIL (build) $name"; sed 's/^/    /' "$log.build" | tail -40
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  t1=$(now)
  pkg=$(grep -oP '^name\s*=\s*"\K[^"]+' "$d/rustyswift.toml" | head -1)
  bin="$ROOT/$d/.build/debug/$pkg"
  args=()
  [[ -f "$d/args" ]] && read -ra args < "$d/args"
  t2=$(now)
  input=/dev/null
  [[ -f "$d/stdin" ]] && input="$ROOT/$d/stdin"
  (cd "$d" && "$bin" "${args[@]}") < "$input" > "$log.stdout" 2> "$log.stderr"; code=$?
  t3=$(now)
  if [[ $code != 0 ]]; then
    echo "FAIL (exit $code) $name"; sed 's/^/    /' "$log.stderr" | tail -20
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  if ! diff -u "$d/expected.out" "$log.stdout" > "$log.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$log.diff" | head -40
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  # lines and files of the app and the library packages it depends on
  dirs=("$d")
  while read -r dep; do dirs+=("$d/$dep"); done < <(grep -oP 'path\s*=\s*"\K[^"]+' "$d/rustyswift.toml")
  files=$(cat <(for x in "${dirs[@]}"; do ls "$x"/src/*.swift; done) | wc -l)
  lines=$(cat $(for x in "${dirs[@]}"; do ls "$x"/src/*.swift; done) | wc -l)
  printf '%-14s %6s %6s %10s %8s\n' "$name" "$lines" "$files" "$(secs "$t0" "$t1")" "$(secs "$t2" "$t3")" >> "$OUT/table.txt"
  pass=$((pass+1)); echo "ok   $name"
done
rm -rf tests/apps/*/.build
cat "$OUT/table.txt"
echo "---- apps: $pass passed, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]

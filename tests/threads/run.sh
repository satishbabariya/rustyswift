#!/usr/bin/env bash
# The threaded executor (`--threads N`; docs/design/proposals/multithreaded-concurrency.md §6):
#
# 1. Every tests/threads/*.swift is an order-independent program (it sorts its results or joins
#    every task before printing). It is compiled with --threads 1, 2 and 4, and without
#    --threads (the default executor); each binary runs $REPEAT times (default 3) and must print
#    its .out file every time. A `// flags: <flags>` line adds compiler flags (`-swift-version 6`
#    for a program Swift 6's region isolation must accept).
# 2. The existing async programs of tests/run and tests/conformance (those that await, start a
#    task or declare an actor) are compiled with --threads 1: one worker keeps the default
#    executor's order, so they must print their .out files exactly. Their `// flags:`,
#    `// trap:` / `// expect-trap` and `.in` conventions are those of their own suites; the
#    conformance programs listed in its xfail.txt are skipped.
#
# Usage: tests/threads/run.sh [name-filter]     (REPEAT=n to run each binary n times)
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc || exit 1
RUSTYSWIFTC=target/debug/rustyswiftc
OUT=tests/threads/out
mkdir -p "$OUT"
filter="${1:-}"
repeat="${REPEAT:-3}"
pass=0; fail=0; failed=()

ok() { pass=$((pass+1)); echo "ok   $1"; }
bad() { fail=$((fail+1)); failed+=("$1"); echo "FAIL ($2) $1"; [[ -n "${3:-}" ]] && sed 's/^/    /' "$3" | head -30; }

# 1. order-independent programs at several worker counts
for f in tests/threads/*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  # `// flags: <flags>` (`-swift-version 6`) are passed at every worker count
  read -ra extra <<< "$(grep -oP '^// flags: \K.*' "$f" || true)"
  for n in default 1 2 4; do
    label="$name@$n"
    flags=("${extra[@]}"); [[ $n != default ]] && flags+=(--threads "$n")
    exe="$OUT/$name-$n"
    if ! "$RUSTYSWIFTC" "${flags[@]}" "$f" -o "$exe" 2> "$exe.stderr"; then
      bad "$label" compile "$exe.stderr"; continue
    fi
    verdict=""
    for ((k = 1; k <= repeat; k++)); do
      timeout 60 "$exe" > "$exe.stdout" 2> "$exe.run.stderr" < /dev/null; code=$?
      if [[ $code != 0 ]]; then verdict="exit $code, run $k"; cat "$exe.run.stderr" > "$exe.diff"; break; fi
      if ! diff -u "${f%.swift}.out" "$exe.stdout" > "$exe.diff"; then verdict="output, run $k"; break; fi
    done
    if [[ -n "$verdict" ]]; then bad "$label" "$verdict" "$exe.diff"; else ok "$label"; fi
  done
done

# 2. the async programs of the other suites, on one worker of the threaded executor
declare -A xfail=()
while read -r name _; do
  [[ -z "${name:-}" || "$name" == \#* ]] && continue
  xfail[$name]=1
done < <(cat tests/conformance/xfail.txt 2>/dev/null)
for f in tests/run/*.swift tests/conformance/[0-9]*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  [[ -n "${xfail[$name]:-}" ]] && continue
  grep -qE '\bawait\b|\bTask\b|\bactor\b|withTaskGroup|withThrowingTaskGroup' "$f" || continue
  label="$(basename "$(dirname "$f")")/$name@1"
  read -ra flags <<< "$(grep -oP '^// flags: \K.*' "$f" || true)"
  exe="$OUT/$name-suite"
  if ! "$RUSTYSWIFTC" "${flags[@]}" --threads 1 "$f" -o "$exe" 2> "$exe.stderr"; then
    bad "$label" compile "$exe.stderr"; continue
  fi
  input=/dev/null; [[ -f "${f%.swift}.in" ]] && input="${f%.swift}.in"
  trap_want=$(grep -oP '^// trap: \K.*' "$f" || true)
  if [[ -n "$trap_want" ]] || grep -q '^// expect-trap' "$f"; then
    timeout 60 "$exe" > "$exe.stdout" 2> "$exe.run.stderr" < "$input"; code=$?
    if [[ $code == 0 || $code == 124 ]] || ! grep -qF -- "$trap_want" "$exe.run.stderr"; then
      bad "$label" "expected a trap, exit $code" "$exe.run.stderr"; continue
    fi
  elif [[ $f == tests/run/* ]]; then
    # (tests/run compares stdout and stderr together)
    timeout 60 "$exe" > "$exe.stdout" 2>&1 < "$input"; code=$?
    [[ $code == 124 ]] && { bad "$label" timeout; continue; }
  else
    timeout 60 "$exe" > "$exe.stdout" 2> "$exe.run.stderr" < "$input"; code=$?
    [[ $code != 0 ]] && { bad "$label" "exit $code" "$exe.run.stderr"; continue; }
  fi
  if ! diff -u "${f%.swift}.out" "$exe.stdout" > "$exe.diff"; then bad "$label" output "$exe.diff"; continue; fi
  ok "$label"
done

echo "----"
echo "threads: $pass passed, $fail failed"
if ((fail > 0)); then printf '  %s\n' "${failed[@]}"; exit 1; fi

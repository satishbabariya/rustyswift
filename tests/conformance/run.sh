#!/usr/bin/env bash
# Conformance corpus: tests/conformance/NNN_topic.swift is a program that is also valid Swift
# (only rustyswift's documented ownership spellings such as `copy x` and `borrowing`, which are
# Swift 5.9+ syntax too). NNN_topic.out holds the output Swift produces for it.
#
# For each program: compile with target/debug/rustyswiftc, run it, compare stdout with the .out file.
# A program must compile without warnings unless it contains the line `// expect-warning` (Swift
# warns about it too).
# A program containing the line `// expect-trap` must stop with a runtime trap (non-zero exit);
# only the stdout printed before the trap is compared. (A real Swift binary loses buffered stdout
# when it traps into a pipe; the .out files hold what a terminal shows.)
#
# tests/conformance/xfail.txt lists known failures, one per line: `<name> #<issue> <reason>`.
# Lines starting with `#` are comments. A listed program that fails is XFAIL and does not fail
# the run; a listed program that passes is reported as XPASS so the entry can be removed
# (it fails the run only with STRICT_XPASS=1).
#
# Usage: tests/conformance/run.sh [-v] [name-filter]
#   -v   show the compiler error / diff for XFAIL programs too
set -u
cd "$(dirname "$0")/../.."
verbose=0
if [[ "${1:-}" == "-v" ]]; then verbose=1; shift; fi
filter="${1:-}"

cargo build -q -p rustyswiftc || exit 1
RUSTYSWIFTC=target/debug/rustyswiftc
DIR=tests/conformance
OUT=target/conformance
mkdir -p "$OUT"

declare -A xfail_issue=()
if [[ -f "$DIR/xfail.txt" ]]; then
  while read -r name issue _; do
    [[ -z "${name:-}" || "$name" == \#* ]] && continue
    xfail_issue[$name]="$issue"
  done < "$DIR/xfail.txt"
fi

pass=0; fail=0; xfail=0; xpass=0; total=0
failed=(); xpassed=()
rows=()
details=()

for f in "$DIR"/[0-9]*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  total=$((total+1))
  exe="$OUT/$name"
  kind=""
  if ! "$RUSTYSWIFTC" "$f" -o "$exe" 2> "$OUT/$name.stderr"; then
    kind="compile"
    info=$(grep -m1 -E '^error' "$OUT/$name.stderr" | cut -c1-110)
    detail=$(sed 's/^/    /' "$OUT/$name.stderr" | head -30)
  else
    timeout 10 "$exe" > "$OUT/$name.stdout" 2> "$OUT/$name.run.stderr"; code=$?
    if grep -q '^// expect-trap' "$f"; then
      if [[ $code == 0 ]]; then kind="no-trap"; elif [[ $code == 124 ]]; then kind="timeout"; fi
    else
      if [[ $code == 124 ]]; then kind="timeout"; elif [[ $code != 0 ]]; then kind="exit $code"; fi
    fi
    if [[ -z "$kind" ]] && ! diff -u "${f%.swift}.out" "$OUT/$name.stdout" > "$OUT/$name.diff"; then
      kind="output"
    fi
    info=""
    if [[ -n "$kind" ]]; then
      info=$(head -c 110 "$OUT/$name.run.stderr" | head -1)
      detail=$( { sed 's/^/    /' "$OUT/$name.run.stderr" | head -10; [[ -s "$OUT/$name.diff" ]] && sed 's/^/    /' "$OUT/$name.diff" | head -40; } )
    fi
    # the program compiles without warnings, as Swift compiles it, unless it says
    # `// expect-warning` (Swift warns too); #189
    if [[ -z "$kind" ]] && grep -q '^warning' "$OUT/$name.stderr" && ! grep -q '^// expect-warning' "$f"; then
      kind="warnings"
      info=$(grep -m1 '^warning' "$OUT/$name.stderr" | cut -c1-110)
      detail=$(sed 's/^/    /' "$OUT/$name.stderr" | head -30)
    fi
  fi
  issue="${xfail_issue[$name]:-}"
  if [[ -z "$kind" ]]; then
    if [[ -n "$issue" ]]; then
      status="XPASS"; xpass=$((xpass+1)); xpassed+=("$name")
    else
      status="ok"; pass=$((pass+1))
    fi
  elif [[ -n "$issue" ]]; then
    status="xfail"; xfail=$((xfail+1))
    [[ $verbose == 1 ]] && details+=("--- $name ($kind)"$'\n'"$detail")
  else
    status="FAIL"; fail=$((fail+1)); failed+=("$name")
    details+=("--- $name ($kind)"$'\n'"$detail")
  fi
  rows+=("$(printf '%-36s %-6s %-9s %-6s %s' "$name" "$status" "${kind:--}" "${issue:--}" "$info")")
  printf '%s\n' "${rows[-1]}"
done

for d in "${details[@]}"; do printf '%s\n' "$d"; done

echo "----"
passed_all=$((pass+xpass))
rate=0
[[ $total -gt 0 ]] && rate=$((100 * passed_all / total))
echo "conformance: $passed_all/$total pass ($rate%), $xfail known failures (xfail), $fail unexpected failures, $xpass unexpected passes"
[[ $fail -gt 0 ]] && echo "unexpected failures: ${failed[*]}"
[[ $xpass -gt 0 ]] && echo "unexpected passes (remove from xfail.txt): ${xpassed[*]}"
[[ $fail == 0 ]] || exit 1
if [[ $xpass -gt 0 && "${STRICT_XPASS:-0}" == 1 ]]; then exit 1; fi
exit 0

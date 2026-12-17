#!/usr/bin/env bash
# Implicit copies (docs/design/proposals/implicit-copies.md): every conformance program that uses
# an ownership spelling is rewritten as plain Swift (`strip.py`: no `copy`, `borrowing`, `borrow`
# or `Copyable`), compiled in the default mode (implicit copies on; `--implicit-copies` is passed
# anyway, so the test does not depend on the default), run, and its stdout compared with the
# program's .out (Swift's output).
#
# xfail.txt lists known failures, one per line: `<name> <reason>`. A listed program that fails is
# XFAIL; one that passes is XPASS and fails the run, so the entry is removed.
#
# Usage: tests/implicit_copies/run.sh [name-filter]
set -u
cd "$(dirname "$0")/../.."
filter="${1:-}"
cargo build -q -p rustyswiftc || exit 1
RUSTYSWIFTC=target/debug/rustyswiftc
DIR=tests/implicit_copies
OUT=target/implicit_copies
rm -rf "$OUT"; mkdir -p "$OUT/src"
python3 "$DIR/strip.py" tests/conformance "$OUT/src" || exit 1

declare -A xfail=()
while read -r name _; do
  [[ -z "${name:-}" || "$name" == \#* ]] && continue
  xfail[$name]=1
done < "$DIR/xfail.txt"

pass=0; fail=0; xf=0; failed=()
for f in "$OUT"/src/*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  want="tests/conformance/$name.out"
  ok=1
  if ! "$RUSTYSWIFTC" --implicit-copies "$f" -o "$OUT/$name" 2> "$OUT/$name.stderr"; then
    ok=0; why="compile: $(grep -m1 '^error' "$OUT/$name.stderr" | cut -c1-100)"
  else
    timeout 10 "$OUT/$name" > "$OUT/$name.stdout" 2> /dev/null; code=$?
    if grep -q '^// expect-trap' "$f"; then
      # only the output printed before the trap is compared
      [[ $code == 0 ]] && { ok=0; why="no trap"; }
      [[ $ok == 1 ]] && ! head -c "$(stat -c %s "$OUT/$name.stdout")" "$want" | cmp -s - "$OUT/$name.stdout" && { ok=0; why="output"; }
    elif [[ $code != 0 ]]; then
      ok=0; why="exit $code"
    elif ! diff -u "$want" "$OUT/$name.stdout" > "$OUT/$name.diff"; then
      ok=0; why="output"
    fi
  fi
  if [[ $ok == 1 && -n "${xfail[$name]:-}" ]]; then
    echo "XPASS $name (remove it from xfail.txt)"; fail=$((fail+1)); failed+=("$name")
  elif [[ $ok == 1 ]]; then
    pass=$((pass+1))
  elif [[ -n "${xfail[$name]:-}" ]]; then
    xf=$((xf+1))
  else
    echo "FAIL $name ($why)"; sed 's/^/    /' "$OUT/$name.stderr" | head -20
    fail=$((fail+1)); failed+=("$name")
  fi
done
echo "---- implicit copies: $pass passed, $xf known failures, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]

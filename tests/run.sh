#!/usr/bin/env bash
# End-to-end tests: compile every tests/run/*.swift, run it (with the .in file as its input, if
# there is one), diff stdout with the .out file;
# each `// warning: <text>` must be in its compiler output (`// not-warning: <text>` must not);
# every tests/fail/*.swift must fail to compile with each `// error: <text>` in stderr
# and with no `// not-error: <text>` anywhere in stderr (e.g. a Rust spelling that leaked).
# `// flags: <flags>` passes compiler flags (`--no-implicit-copies`, `-W implicit-copy`).
set -u
cd "$(dirname "$0")/.."
cargo build -q --workspace || exit 1
RUSTYSWIFTC=target/debug/rustyswiftc
OUT=tests/out
mkdir -p "$OUT"
pass=0; fail=0; failed=()
filter="${1:-}"
for f in tests/run/*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  read -ra flags <<< "$(grep -oP '^// flags: \K.*' "$f" || true)"
  if ! "$RUSTYSWIFTC" "${flags[@]}" "$f" -o "$OUT/$name" 2> "$OUT/$name.stderr"; then
    echo "FAIL (compile) $name"; sed 's/^/    /' "$OUT/$name.stderr" | head -40
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  # `// warning: <text>`: the compiler's stderr must contain <text>; `// not-warning: <text>`:
  # it must not (#427)
  warn_ok=1
  while IFS= read -r want; do
    if ! grep -qF -- "$want" "$OUT/$name.stderr"; then
      echo "FAIL (missing warning) $name: wanted '$want'"; sed 's/^/    /' "$OUT/$name.stderr" | head -20; warn_ok=0
    fi
  done < <(grep -oP '^// warning: \K.*' "$f")
  while IFS= read -r unwanted; do
    if grep -qF -- "$unwanted" "$OUT/$name.stderr"; then
      echo "FAIL (unwanted warning text) $name: '$unwanted'"; grep -nF -- "$unwanted" "$OUT/$name.stderr" | head -5 | sed 's/^/    /'; warn_ok=0
    fi
  done < <(grep -oP '^// not-warning: \K.*' "$f")
  if [[ $warn_ok == 0 ]]; then fail=$((fail+1)); failed+=("$name"); continue; fi
  # `// trap: <text>`: the program must stop with a runtime trap whose message contains <text>
  trap_want=$(grep -oP '^// trap: \K.*' "$f" || true)
  if [[ -n "$trap_want" ]]; then
    "$OUT/$name" > "$OUT/$name.stdout" 2> "$OUT/$name.trap"; code=$?
    if [[ $code == 0 ]] || ! grep -qF -- "$trap_want" "$OUT/$name.trap"; then
      echo "FAIL (expected trap '$trap_want', exit $code) $name"; sed 's/^/    /' "$OUT/$name.trap" | head -10
      fail=$((fail+1)); failed+=("$name"); continue
    fi
  fi
  if [[ -n "$trap_want" ]] && ! diff -u "${f%.swift}.out" "$OUT/$name.stdout" > "$OUT/$name.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$OUT/$name.diff"
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  # `<name>.in`, if there is one, is the program's standard input
  input=/dev/null; [[ -f "${f%.swift}.in" ]] && input="${f%.swift}.in"
  if [[ -z "$trap_want" ]] && ! diff -u "${f%.swift}.out" <("$OUT/$name" < "$input" 2>&1) > "$OUT/$name.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$OUT/$name.diff"
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  pass=$((pass+1)); echo "ok   $name"
done
for f in tests/fail/*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  read -ra flags <<< "$(grep -oP '^// flags: \K.*' "$f" || true)"
  if "$RUSTYSWIFTC" "${flags[@]}" "$f" -o "$OUT/fail_$name" 2> "$OUT/fail_$name.stderr"; then
    echo "FAIL (compiled, expected error) $name"; fail=$((fail+1)); failed+=("$name"); continue
  fi
  ok=1
  while IFS= read -r want; do
    if ! grep -qF -- "$want" "$OUT/fail_$name.stderr"; then
      echo "FAIL (missing diagnostic) $name: wanted '$want'"; sed 's/^/    /' "$OUT/fail_$name.stderr" | head -30; ok=0
    fi
  done < <(grep -oP '^// error: \K.*' "$f")
  while IFS= read -r unwanted; do
    if grep -qF -- "$unwanted" "$OUT/fail_$name.stderr"; then
      echo "FAIL (unwanted diagnostic text) $name: '$unwanted'"; grep -nF -- "$unwanted" "$OUT/fail_$name.stderr" | head -5 | sed 's/^/    /'; ok=0
    fi
  done < <(grep -oP '^// not-error: \K.*' "$f")
  if [[ $ok == 1 ]]; then pass=$((pass+1)); echo "ok   $name (expected error)"; else fail=$((fail+1)); failed+=("$name"); fi
done
# implicit copies: the conformance programs as plain Swift, with `--implicit-copies`
if tests/implicit_copies/run.sh > "$OUT/implicit_copies.log" 2>&1; then
  pass=$((pass+1)); echo "ok   implicit_copies ($(tail -1 "$OUT/implicit_copies.log" | sed 's/^---- //'))"
else
  echo "FAIL implicit_copies"; sed 's/^/    /' "$OUT/implicit_copies.log" | tail -40
  fail=$((fail+1)); failed+=("implicit_copies")
fi
echo "---- $pass passed, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]

#!/usr/bin/env bash
# Multi-file modules, libraries and packages (issue #10).
#
#   programs/<name>/   a directory of .swift files compiled as one module by `rustyswiftc <dir>`;
#                      it must print `expected.out`
#                      (and again with its files listed one by one)
#   fail/<name>/       a module that must not compile (with the rustyswiftc flags in `flags`, if any): every `// error: <text>` (in any of its
#                      files) must be in stderr, no `// not-error: <text>` may be, and every
#                      `// error-at: <file>:<line>` must be the location of a diagnostic
#   packages/<name>/   a package (rustyswift.toml). With `expected.out` it must `rustyswift run` and print
#                      it; with `// error:` lines it must fail to build (as above); a package with
#                      a `tests/` directory must pass `rustyswift test`. A package with a `[rust]`
#                      section needs the Cargo dependencies of tests/interop (crates.io).
#
# Usage: tests/modules/run.sh [filter]
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc -p rustyswift || exit 1
ROOT=$PWD
RUSTYSWIFTC=$ROOT/target/debug/rustyswiftc
RUSTYSWIFT=$ROOT/target/debug/rustyswift
OUT=$ROOT/tests/modules/out
rm -rf "$OUT"; mkdir -p "$OUT"
export RUSTYSWIFT_CACHE_DIR="$OUT/cache"
filter="${1:-}"
pass=0; fail=0; failed=()

ok()  { pass=$((pass+1)); echo "ok   $1"; }
bad() { fail=$((fail+1)); failed+=("$1"); }

# check_errors <name> <dir> <stderr>: the `// error:`, `// not-error:` and `// error-at:` lines
check_errors() {
  local name=$1 dir=$2 err=$3 good=1 want file line
  while IFS= read -r want; do
    if ! grep -qF -- "$want" "$err"; then echo "FAIL (missing diagnostic) $name: wanted '$want'"; good=0; fi
  done < <(cat "$dir"/*.swift | grep -oP '^// error: \K.*')
  while IFS= read -r want; do
    if grep -qF -- "$want" "$err"; then echo "FAIL (unwanted diagnostic text) $name: '$want'"; good=0; fi
  done < <(cat "$dir"/*.swift | grep -oP '^// not-error: \K.*')
  while IFS= read -r want; do
    file=${want%:*}; line=${want##*:}
    if ! grep -qE -- "--> .*/$file:$line:[0-9]+$" "$err"; then
      echo "FAIL (no diagnostic at $file:$line) $name"; good=0
    fi
  done < <(cat "$dir"/*.swift | grep -oP '^// error-at: \K.*')
  if [[ $good == 1 ]]; then ok "$name (expected error)"; else sed 's/^/    /' "$err" | head -40; bad "$name"; fi
}

for d in tests/modules/programs/*/; do
  name=programs/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  bin="$OUT/$(basename "$d")"
  if ! "$RUSTYSWIFTC" "$d" -o "$bin" 2> "$bin.stderr"; then
    echo "FAIL (compile) $name"; sed 's/^/    /' "$bin.stderr" | head -40; bad "$name"; continue
  fi
  if ! diff -u "$d/expected.out" <("$bin" 2>&1) > "$bin.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$bin.diff"; bad "$name"; continue
  fi
  if ! "$RUSTYSWIFTC" "$d"/*.swift -o "$bin.files" 2> "$bin.stderr" || ! diff -q "$d/expected.out" <("$bin.files" 2>&1) > /dev/null; then
    echo "FAIL (files listed one by one) $name"; sed 's/^/    /' "$bin.stderr" | head -40; bad "$name"; continue
  fi
  ok "$name"
done

for d in tests/modules/fail/*/; do
  name=fail/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  err="$OUT/fail_$(basename "$d").stderr"
  flags=(); [[ -f "$d/flags" ]] && read -ra flags < "$d/flags"
  if "$RUSTYSWIFTC" "$d" "${flags[@]}" -o "$OUT/fail_$(basename "$d")" 2> "$err"; then
    echo "FAIL (compiled, expected error) $name"; bad "$name"; continue
  fi
  check_errors "$name" "${d%/}" "$err"
done

# Packages build into their own .build directories; start from scratch.
rm -rf tests/modules/packages/*/.build
for d in tests/modules/packages/*/; do
  name=packages/$(basename "$d")
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  log="$OUT/pkg_$(basename "$d")"
  if cat "$d"/src/*.swift | grep -q '^// error: '; then
    if (cd "$d" && "$RUSTYSWIFT" build) > "$log.stdout" 2> "$log.stderr"; then
      echo "FAIL (built, expected error) $name"; bad "$name"; continue
    fi
    check_errors "$name" "${d%/}/src" "$log.stderr"
    continue
  fi
  if [[ -f "$d/expected.out" ]]; then
    if ! (cd "$d" && "$RUSTYSWIFT" run) > "$log.stdout" 2> "$log.stderr"; then
      echo "FAIL (run) $name"; sed 's/^/    /' "$log.stderr" | tail -40; bad "$name"; continue
    fi
    if ! diff -u "$d/expected.out" "$log.stdout" > "$log.diff"; then
      echo "FAIL (output) $name"; sed 's/^/    /' "$log.diff"; bad "$name"; continue
    fi
    ok "$name (run)"
  fi
  if [[ -d "$d/tests" ]]; then
    if ! (cd "$d" && "$RUSTYSWIFT" test) > "$log.test" 2>&1; then
      echo "FAIL (rustyswift test) $name"; sed 's/^/    /' "$log.test" | tail -40; bad "$name"; continue
    fi
    ok "$name (test)"
  fi
done
rm -rf tests/modules/packages/*/.build

echo "---- modules: $pass passed, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]

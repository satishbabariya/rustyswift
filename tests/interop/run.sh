#!/usr/bin/env bash
# Rust-crate interop tests: rustyswift programs that use procedural macros and crates.io crates.
#
#   derive_hello/lib.rs  a dependency-free `proc_macro_derive`, compiled here with the pinned rustc
#   deps/Cargo.toml      serde + serde_json, built by `rustyswift --deps` (needs crates.io the first time)
#
# Every tests/interop/*.swift is compiled with `rustyswift build --deps tests/interop/deps
# --extern derive_hello=…`. A program with a `<name>.out` file must run and print exactly that;
# a program with `// error: <text>` lines must fail to compile with each text in stderr and with
# no `// not-error: <text>` anywhere in stderr (the same conventions as tests/run.sh).
#
# Usage: tests/interop/run.sh [filter]
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc -p rustyswift || exit 1
RUSTYSWIFT=target/debug/rustyswift
OUT=tests/interop/out
rm -rf "$OUT"; mkdir -p "$OUT"
filter="${1:-}"
export RUSTYSWIFT_CACHE_DIR="$OUT/cache"

# The proc-macro crate must come from the same rustc as rustyswiftc: the pinned toolchain
# (rust-toolchain.toml applies here).
rustc --edition 2024 --crate-type proc-macro --crate-name derive_hello -C debuginfo=0 \
  --out-dir "$OUT" tests/interop/derive_hello/lib.rs || exit 1
hello=$(ls "$OUT"/libderive_hello.{so,dylib} "$OUT"/derive_hello.dll 2>/dev/null | head -1)
CRATES=(--deps tests/interop/deps --extern "derive_hello=$hello")

# Build the Cargo dependencies once up front, so their build output is not mixed into the tests.
"$RUSTYSWIFT" build "${CRATES[@]}" tests/interop/derive_hello.swift -o "$OUT/warmup" > "$OUT/warmup.log" 2>&1 \
  || { echo "FAIL building the Rust dependencies"; sed 's/^/    /' "$OUT/warmup.log" | tail -40; exit 1; }

pass=0; fail=0; failed=()
for f in tests/interop/*.swift; do
  name=$(basename "$f" .swift)
  [[ -n "$filter" && "$name" != *"$filter"* ]] && continue
  if grep -q '^// error: ' "$f"; then
    if "$RUSTYSWIFT" build "${CRATES[@]}" "$f" -o "$OUT/$name" 2> "$OUT/$name.stderr"; then
      echo "FAIL (compiled, expected error) $name"; fail=$((fail+1)); failed+=("$name"); continue
    fi
    ok=1
    while IFS= read -r want; do
      if ! grep -qF -- "$want" "$OUT/$name.stderr"; then
        echo "FAIL (missing diagnostic) $name: wanted '$want'"; ok=0
      fi
    done < <(grep -oP '^// error: \K.*' "$f")
    while IFS= read -r unwanted; do
      if grep -qF -- "$unwanted" "$OUT/$name.stderr"; then
        echo "FAIL (unwanted diagnostic text) $name: '$unwanted'"; ok=0
      fi
    done < <(grep -oP '^// not-error: \K.*' "$f")
    if [[ $ok == 1 ]]; then pass=$((pass+1)); echo "ok   $name (expected error)"
    else sed 's/^/    /' "$OUT/$name.stderr" | head -40; fail=$((fail+1)); failed+=("$name"); fi
    continue
  fi
  if ! "$RUSTYSWIFT" build "${CRATES[@]}" "$f" -o "$OUT/$name" 2> "$OUT/$name.stderr"; then
    echo "FAIL (compile) $name"; sed 's/^/    /' "$OUT/$name.stderr" | head -40
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  if ! diff -u "${f%.swift}.out" <("$OUT/$name" 2>&1) > "$OUT/$name.diff"; then
    echo "FAIL (output) $name"; sed 's/^/    /' "$OUT/$name.diff"
    fail=$((fail+1)); failed+=("$name"); continue
  fi
  pass=$((pass+1)); echo "ok   $name"
done
echo "---- interop: $pass passed, $fail failed ${failed[*]:-}"
[[ $fail == 0 ]]

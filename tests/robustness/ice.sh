#!/usr/bin/env bash
# No-ICE harness: run rustyswiftc over every program we have (tests/run, tests/fail, examples,
# tests/conformance, tests/robustness/corpus) and assert that it always ends with a normal
# success or a normal error. It must never:
#   - print "internal compiler error", "panicked at", "unexpected panic",
#     "the compiler unexpectedly panicked" or "overflowed its stack";
#   - die from a signal (exit status > 128, e.g. a stack overflow abort), or exit with 101;
#   - run longer than $ICE_TIMEOUT seconds (default 120).
#
# Known, already-filed problems are allow-listed in tests/robustness/known.txt:
#   file: <path relative to the repo root>   # <issue> <note>
# A listed file that still ICEs is reported as "known"; one that no longer ICEs is reported
# as "fixed?" so the entry can be removed (pass --strict to make that an error).
#
# Deep-nesting and long-chain programs are generated from tests/robustness/deep.sh (as deep:NAME);
# `limit NAME SECS` there gives one of them a tighter time limit (compile-time regressions).
#
# Usage: tests/robustness/ice.sh [--strict] [filter]
#   ICE_FUZZ_SECS=N   additionally run `rustyswift-fuzz ice` (generated and mutated programs) for N seconds
#   ICE_FUZZ_SEED=S   seed for that run (default: 1)
#   RUSTYSWIFTC=path      compiler to test (default: target/debug/rustyswiftc, built first)
set -u
cd "$(dirname "$0")/../.."
ROOT=$PWD
strict=0
if [[ "${1:-}" == "--strict" ]]; then strict=1; shift; fi
filter="${1:-}"
timeout_s="${ICE_TIMEOUT:-120}"
if [[ -z "${RUSTYSWIFTC:-}" ]]; then
  cargo build -q -p rustyswiftc -p rustyswift-fuzz || exit 1
  RUSTYSWIFTC=$ROOT/target/debug/rustyswiftc
fi
KNOWN=tests/robustness/known.txt
OUT=$ROOT/tests/out/robustness
mkdir -p "$OUT"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

known_issue() { # prints the issue note for a known file, empty if not listed
  [[ -f "$KNOWN" ]] || return 0
  grep -E "^file:[[:space:]]*$1([[:space:]]|$)" "$KNOWN" | head -1 | sed -E 's/^file:[[:space:]]*[^[:space:]]+[[:space:]]*(#[[:space:]]*)?//'
}

# deep:NAME programs from deep.sh
repeat() { local u=$1 n=$2 out=""; while ((n > 0)); do ((n & 1)) && out+=$u; u+=$u; ((n >>= 1)); done; printf '%s' "$out"; }
mkdir -p "$work/deep"
deep() { { printf '%s' "$3"; repeat "$4" "$2"; printf '%s' "$5"; repeat "$6" "$2"; printf '\n'; } > "$work/deep/$1.swift"; }
# `limit NAME SECS`: a tighter time limit for deep:NAME (a compile-time regression test)
declare -A limits=()
limit() { limits[$1]=$2; }
# shellcheck source=deep.sh
source tests/robustness/deep.sh

markers='internal compiler error|panicked at|unexpected panic|the compiler unexpectedly panicked|overflowed its stack'
files=()
for d in tests/run tests/fail examples tests/conformance tests/robustness/corpus; do
  [[ -d $d ]] || continue
  while IFS= read -r f; do files+=("$f"); done < <(find "$d" -name '*.swift' | sort)
done
for f in "$work"/deep/*.swift; do files+=("deep:$(basename "$f" .swift)"); done

ok=0; bad=0; known=0; fixed=0; bad_list=(); fixed_list=()
for f in "${files[@]}"; do
  [[ -n "$filter" && "$f" != *"$filter"* ]] && continue
  name=$(echo "$f" | tr '/:' '__')
  src=$ROOT/$f
  [[ $f == deep:* ]] && src=$work/deep/${f#deep:}.swift
  t_s=$timeout_s
  [[ $f == deep:* && -n "${limits[${f#deep:}]:-}" ]] && t_s=${limits[${f#deep:}]}
  # run in a scratch directory: rustc drops rustc-ice-*.txt files into the cwd
  (cd "$work" && timeout "$t_s" "$RUSTYSWIFTC" "$src" -o "$work/a.out" > "$OUT/$name.stderr" 2>&1) 2>/dev/null
  code=$?
  why=""
  if grep -qE "$markers" "$OUT/$name.stderr"; then why=$(grep -m1 -oE "$markers.*" "$OUT/$name.stderr" | cut -c1-160)
  elif [[ $code == 124 ]]; then why="timeout after ${t_s}s"
  elif [[ $code -gt 128 ]]; then why="killed by signal $((code - 128))"
  elif [[ $code == 101 ]]; then why="exit status 101 (panic)"
  fi
  note=$(known_issue "$f")
  if [[ -n "$why" ]]; then
    if [[ -n "$note" ]]; then
      known=$((known+1)); echo "known $f: $why  [$note]"
    else
      bad=$((bad+1)); bad_list+=("$f"); echo "ICE   $f: $why"
      grep -vE '^\s*$' "$OUT/$name.stderr" | head -15 | sed 's/^/      /'
    fi
  else
    if [[ -n "$note" ]]; then
      fixed=$((fixed+1)); fixed_list+=("$f"); echo "fixed? $f no longer ICEs (exit $code); remove it from $KNOWN  [$note]"
    fi
    ok=$((ok+1))
  fi
  rm -f "$work"/rustc-ice-*.txt
done
echo "---- no-ICE corpus: $ok clean, $known known, $bad ICE ${bad_list[*]:-}"

fuzz_status=0
if [[ "${ICE_FUZZ_SECS:-0}" -gt 0 ]]; then
  fuzz_bin=${RUSTYSWIFT_FUZZ:-$ROOT/target/debug/rustyswift-fuzz}
  "$fuzz_bin" ice --rustyswiftc "$RUSTYSWIFTC" --time "$ICE_FUZZ_SECS" --seed "${ICE_FUZZ_SEED:-1}" \
    --corpus tests --corpus examples --known "$KNOWN" --out "$OUT/fuzz" || fuzz_status=1
fi

[[ $bad == 0 && $fuzz_status == 0 && ( $strict == 0 || $fixed == 0 ) ]]

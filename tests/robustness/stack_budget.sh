#!/usr/bin/env bash
# Stack budget: how much stack the compiler uses per level of an expression tree stays within a
# budget. The passes after the parser recurse once per level (a link of a chain `f()()…`, a level
# of nesting `((…))`), so a function on that recursion that grows a big stack frame multiplies
# the stack a deep program needs (in a debug build, every local of a function has its own slot:
# `call` once took 80 KiB per level, and the 4096-link chain needed 340 MiB).
#
# Each shape is compiled at the parser's limits (`MAX_CHAIN`, `MAX_DEPTH`, `MAX_TREE_HEIGHT` in
# crates/rustyswift-syntax/src/parser/mod.rs) with a compiler thread of
#   RUST_MIN_STACK = 4 MiB + LEVELS x BUDGET KiB
# and must not overflow it. The budgets are about 1.5x what a debug build uses today (a release
# build uses less); `COMPILER_STACK` in crates/rustyswiftc/src/main.rs is sized from them. If a
# change trips one, shrink the frame that grew (move the big, rarely used part of the function on
# the recursion into an `#[inline(never)]` function) rather than raising the budget.
#
# Usage: tests/robustness/stack_budget.sh [filter]
#   RUSTYSWIFTC=path   compiler to test (default: target/debug/rustyswiftc, built first)
set -u
cd "$(dirname "$0")/../.."
ROOT=$PWD
filter="${1:-}"
if [[ -z "${RUSTYSWIFTC:-}" ]]; then
  cargo build -q -p rustyswiftc || exit 1
  RUSTYSWIFTC=$ROOT/target/debug/rustyswiftc
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

repeat() { local u=$1 n=$2 out=""; while ((n > 0)); do ((n & 1)) && out+=$u; u+=$u; ((n >>= 1)); done; printf '%s' "$out"; }
# two chains of N links, one at the leaf of the other: PREFIX (LEAF LINK×N) LINK×N
nested2() { printf '%s(%s%s)%s\n' "$1" "$2" "$(repeat "$3" "$4")" "$(repeat "$3" "$4")"; }
# K chains of N links, each at the leaf of the next
nestedk() { local e=$2 i; for ((i = 0; i < $5; i++)); do e="($e$(repeat "$3" "$4"))"; done; printf '%s%s\n' "$1" "$e"; }

pass=0
fail=0
markers='internal compiler error|panicked at|unexpected panic|overflowed its stack'
# check NAME LEVELS BUDGET_KIB: compile $work/NAME.swift with that stack
check() {
  local name=$1 levels=$2 budget=$3
  [[ -n $filter && $name != *$filter* ]] && return
  local stack=$(((4 << 20) + levels * budget * 1024)) out rc
  out=$(RUST_MIN_STACK=$stack "$RUSTYSWIFTC" "$work/$name.swift" -o "$work/$name" 2>&1)
  rc=$?
  if ((rc > 128 || rc == 101)) || grep -qE "$markers" <<<"$out"; then
    echo "FAIL $name: overflowed $((stack >> 20)) MiB ($levels levels at $budget KiB each, + 4 MiB)"
    grep -E "$markers" <<<"$out" | head -3 | sed 's/^/    /'
    fail=$((fail + 1))
  else
    pass=$((pass + 1))
  fi
}
# shape NAME LEVELS BUDGET_KIB PREFIX BEFORE MIDDLE AFTER: PREFIX + BEFORE×LEVELS + MIDDLE + AFTER×LEVELS
shape() {
  { printf '%s' "$4"; repeat "$5" "$2"; printf '%s' "$6"; repeat "$7" "$2"; printf '\n'; } > "$work/$1.swift"
  check "$1" "$2" "$3"
}

# chains at MAX_CHAIN (subscripts and method calls at 2000: rustc's own passes are slower there)
shape call_chain_4096       4096 8  $'func f() {}\nlet v = f' '' '' '()'
shape binary_chain_4096     4096 8  'let v = 1' ' + 1' '' ''
shape string_concat_4096    4096 8  'let v = "a"' ' + "a"' '' ''
shape member_chain_4096     4096 8  $'let x = 1\nlet v = x' '' '' '.y'
shape bang_chain_4096       4096 8  $'let x: Int? = 1\nlet v = x' '' '' '!'
shape else_if_4096          4096 5  $'let x = true\nvar n = 0\n' 'if x { n = 1 } else ' $'{ n = 2 }\nprint(n)' ''
shape subscript_chain_2000  2000 12 $'let x = [1]\nlet v = x' '' '' '[0]'
shape method_chain_2000     2000 20 $'let x = [1]\nlet v = x' '' '' '.reversed()'
# nesting at MAX_DEPTH
shape paren_120             120  24 'let v = ' '(' '1' ')'
shape closure_call_120      120  40 'let v = ' '{ ' '1' ' }()'
shape if_120                120  20 $'let x = true\n' 'if x { ' 'print(1)' ' }'
# chains at the leaf of chains, right below MAX_TREE_HEIGHT
nested2 'let v = ' '1' ' + 1' 2990 > "$work/nested_binary_5980.swift"
check nested_binary_5980 5980 8
nested2 $'let x = [1]\nlet v = ' 'x' '[0]' 2990 > "$work/nested_subscript_5980.swift"
check nested_subscript_5980 5980 12

# past MAX_TREE_HEIGHT: a normal error, on the default stack
if [[ -z $filter || too_tall == *$filter* ]]; then
  nestedk 'let v = ' '1' ' + 1' 4000 40 > "$work/too_tall.swift"
  out=$("$RUSTYSWIFTC" "$work/too_tall.swift" -o "$work/too_tall" 2>&1)
  rc=$?
  if ((rc == 1)) && grep -q "expression is too complex" <<<"$out" && ! grep -qE "$markers" <<<"$out"; then
    pass=$((pass + 1))
  else
    echo "FAIL too_tall: expected the \"expression is too complex\" error (exit 1), got exit $rc"
    head -5 <<<"$out" | cut -c1-200 | sed 's/^/    /'
    fail=$((fail + 1))
  fi
fi

echo "stack budget: $pass passed, $fail failed"
((fail == 0))

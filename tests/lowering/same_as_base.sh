#!/usr/bin/env bash
# Lowering identity check for the class-inheritance series
# (docs/design/proposals/class-inheritance.md, section 7): a program that does not use class
# inheritance must lower to the same Rust, byte for byte, as with the base revision's compiler.
#
# Usage: tests/lowering/same_as_base.sh [BASE]   (BASE: a commit; default: the merge base with
#        origin/main). The base compiler is built once per commit, under target/lowering-base/.
#
# Every program of tests/run, tests/fail, tests/conformance, examples and the no-ICE corpus is
# lowered by both compilers (`--emit-ast-debug`, metadata only) and the two outputs (the lowered
# Rust and the diagnostics) are compared. rustc's diagnostics come in no fixed order, so they
# are compared as a sorted list. A program that uses inheritance is skipped. That is decided from
# the program's source (a class whose inheritance clause names a class declared in the file, or
# `override`, `super`, `open`), or from the base compiler's diagnostics about inheritance; never
# from the new compiler's output, so a plain program that the new compiler wrongly lowers as a
# hierarchy is reported, not skipped.
set -u
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
BASE=${1:-$(git merge-base HEAD origin/main)}
BASE=$(git rev-parse --verify -q "$BASE^{commit}") || { echo "unknown base revision"; exit 2; }
WORK=$ROOT/target/lowering-base
SRC=$WORK/src-$BASE
BIN=$WORK/target/debug/rustyswiftc
OUT=$ROOT/tests/out/lowering
mkdir -p "$WORK" "$OUT"

# 1. the base compiler
if [[ ! -f "$WORK/built-$BASE" ]]; then
  git worktree remove --force "$SRC" 2>/dev/null
  git worktree add --detach -q "$SRC" "$BASE" || exit 2
  (cd "$SRC" && CARGO_TARGET_DIR="$WORK/target" cargo build -q -p rustyswiftc) || { echo "base build failed"; exit 2; }
  git worktree remove --force "$SRC"
  rm -f "$WORK"/built-*
  touch "$WORK/built-$BASE"
fi
cargo build -q -p rustyswiftc || exit 1
NEW=$ROOT/target/debug/rustyswiftc

# 2. lower everything with both
inheritance='class inheritance|cannot be subclassed|`super` is not supported|`override`|`required`|`open`|override|inherits from|superclass|final class'
# exit 0 when the source uses inheritance (comments and string literals left out)
uses_inheritance='
import re, sys
src = open(sys.argv[1], errors="replace").read()
src = re.sub(r"/\*.*?\*/", " ", src, flags=re.S)
src = re.sub(r"//[^\n]*", " ", src)
src = re.sub(r"\"\"\".*?\"\"\"", "\"\"", src, flags=re.S)
src = re.sub(r"\"(?:[^\"\\\n]|\\.)*\"", "\"\"", src)
member = {"func", "var", "let", "subscript", "init", "deinit", "static", "final"}
classes = {n for n in re.findall(r"\bclass\s+([A-Za-z_]\w*)", src) if n not in member}
for name, sup in re.findall(r"\bclass\s+([A-Za-z_]\w*)\s*(?:<[^>{]*>)?\s*:\s*([A-Za-z_]\w*)", src):
    if name not in member and sup in classes:
        sys.exit(0)
decl = r"(?:func|var|let|init|subscript|class|static|final|convenience|required|public|internal|fileprivate|private|override|open)\b"
used = re.search(r"(?<![.\w])(?:override|open)[ \t]+" + decl, src) or re.search(r"(?<![.\w])super\s*[.\[]", src)
sys.exit(0 if used else 1)
'
# the diagnostics as a sorted list of messages
normalize='
import re, sys
p = sys.argv[1]
lines = open(p, errors="replace").read().split("\n")
blocks, cur = [], []
for l in lines:
    if re.match(r"(error|warning)(\[|:)", l) and cur:
        blocks.append("\n".join(cur)); cur = []
    cur.append(l)
blocks.append("\n".join(cur))
head = blocks[0] if not re.match(r"(error|warning)(\[|:)", blocks[0]) else ""
rest = sorted(b.strip("\n") for b in (blocks[1:] if head else blocks))
open(p, "w").write(head.rstrip("\n") + "\n=== diagnostics ===\n" + "\n\n".join(rest) + "\n")
'
same=0; skipped=0; differ=0; diffs=()
while IFS= read -r f; do
  key=$(echo "$f" | tr '/' '_')
  "$BIN" --emit-ast-debug "$f" --emit=metadata -o "$OUT/$key.base.rmeta" > /dev/null 2> "$OUT/$key.base" < /dev/null
  "$NEW" --emit-ast-debug "$f" --emit=metadata -o "$OUT/$key.new.rmeta" > /dev/null 2> "$OUT/$key.new" < /dev/null
  for v in base new; do python3 -c "$normalize" "$OUT/$key.$v"; done
  # (only the base's diagnostic messages: not rustc's source excerpts, nor the lowered Rust)
  if python3 -c "$uses_inheritance" "$f" || grep -E '^(error|warning)(\[|:)' "$OUT/$key.base" | grep -qE "$inheritance"; then
    skipped=$((skipped+1)); continue
  fi
  if cmp -s "$OUT/$key.base" "$OUT/$key.new"; then
    same=$((same+1))
  else
    differ=$((differ+1)); diffs+=("$f")
    diff -u "$OUT/$key.base" "$OUT/$key.new" > "$OUT/$key.diff"
  fi
done < <(ls tests/run/*.swift tests/fail/*.swift tests/conformance/*.swift examples/*.swift 2>/dev/null; find tests/robustness/corpus -name '*.swift' | sort)

for f in "${diffs[@]}"; do
  key=$(echo "$f" | tr '/' '_')
  echo "DIFFERS $f"; head -20 "$OUT/$key.diff" | sed 's/^/    /'
done
echo "---- lowering: $same identical, $differ differ, $skipped use inheritance (base ${BASE:0:10})"
[[ $differ == 0 ]]

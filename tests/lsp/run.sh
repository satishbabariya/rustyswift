#!/usr/bin/env bash
# Scripted sessions with `rustyswift lsp` (see tests/lsp/README.md), including the ones that run the
# compiler (`# needs-compiler`), which `cargo test` alone skips.
#
# Usage: tests/lsp/run.sh [filter]
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc -p rustyswift || exit 1
export RUSTYSWIFTC=$PWD/target/debug/rustyswiftc
if [[ -n "${1:-}" ]]; then export LSP_SESSION=$1; fi
out=$(cargo test -q -p rustyswift --test lsp_sessions -- --nocapture 2>&1)
code=$?
# (the test harness's progress dots may share a line with a result)
lines=$(sed -E 's/^\.+//' <<< "$out" | grep -E '^(ok |FAIL |skip )|^     got|^thread')
echo "$lines"
n_ok=$(grep -c '^ok ' <<< "$lines")
n_fail=$(grep -c '^FAIL ' <<< "$lines")
echo "---- lsp sessions: $n_ok passed, $n_fail failed"
[[ $code == 0 && $n_fail == 0 ]]

#!/usr/bin/env bash
# Standard-library coverage probes (tests/stdlib/README.md): every probe in tests/stdlib/probes
# must pass unless tests/stdlib/missing.txt lists it, and docs/book/reference/stdlib-coverage.md
# must match the results.
#
# Usage: tests/stdlib/run.sh [filter]       (after a change: tests/stdlib/probe.py write)
set -u
cd "$(dirname "$0")/../.."
cargo build -q -p rustyswiftc || exit 1
exec python3 tests/stdlib/probe.py check "${1:-}"

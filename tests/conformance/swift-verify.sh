#!/usr/bin/env bash
# Verify the expected outputs against real Swift: compile every conformance program (as plain
# Swift, without the ownership spellings) and every stdlib probe with swiftc, run it, and compare
# its stdout with the .out / probe output that rustyswift is tested against. See
# tests/conformance/README.md ("Verified against Swift") and swift_verify.py.
#
# Uses $SWIFTC, else `swiftc` on PATH; without either it prints a note and exits 0, so the
# normal gate does not need a Swift toolchain.
#
# Usage: tests/conformance/swift-verify.sh [-v] [filter]
#   -v   also list the matching programs and the diffs of allowed differences
set -u
cd "$(dirname "$0")/../.."
swiftc="${SWIFTC:-$(command -v swiftc || true)}"
if [[ -z "$swiftc" || ! -x "$swiftc" ]]; then
  echo "swift-verify: skipped (no Swift toolchain: set SWIFTC or put swiftc on PATH)"
  exit 0
fi
echo "swift-verify: $("$swiftc" --version 2>&1 | head -1)"
exec python3 tests/conformance/swift_verify.py "$swiftc" "$@"

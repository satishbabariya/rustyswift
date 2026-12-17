#!/usr/bin/env bash
# Fails if a Rust file outside the allowed set uses the rustc compiler API (`rustc_*` crates).
#
# rustc's internal crates change with every nightly. Keeping their use in a few files is what
# makes a toolchain bump tractable; see docs/maintainers/toolchain-bump.md.
#
# Allowed (paths relative to the repository root):
#   crates/rustyswiftc/src/main.rs         the driver (rustc_driver, rustc_interface, session setup)
#   crates/rustyswiftc/src/module.rs       multi-file modules and library interfaces (sessions, spans)
#   crates/rustyswiftc/src/tokens.rs       synthesized token streams for the lowered AST
#   crates/rustyswiftc/src/rb.rs           the rustc_ast builder
#   crates/rustyswiftc/src/lower/          the lowering (builds rustc_ast through rb.rs)
#   crates/rustyswiftc/src/diagnostics/    rustc diagnostics rewritten in Swift terms
#   crates/rustyswiftc/src/ide.rs          `--ide-facts`: definitions and types for `rustyswift lsp`
#
# A use is `extern crate rustc_…`, `use rustc_…`, or a path `rustc_…::` outside a `//` comment.
# Usage: scripts/check-rustc-api.sh   (exit 0: clean; exit 1: lists the offending lines)
set -u
cd "$(dirname "$0")/.."
allowed='^crates/rustyswiftc/src/(main\.rs|module\.rs|tokens\.rs|rb\.rs|ide\.rs|lower/|diagnostics/)'
bad=0
while IFS= read -r f; do
  [[ "$f" =~ $allowed ]] && continue
  # drop `//` comments (line and trailing), then look for a use of a rustc_* crate
  hits=$(sed -E 's://.*$::' "$f" | grep -nE '(^|[^A-Za-z0-9_])(extern crate rustc_[a-z_]+|use rustc_[a-z_]+|rustc_[a-z_]+::)' || true)
  if [[ -n "$hits" ]]; then
    while IFS= read -r h; do echo "$f:$h"; done <<< "$hits"
    bad=1
  fi
done < <(git ls-files -co --exclude-standard -- '*.rs' | grep -v '^target/')
if [[ $bad == 1 ]]; then
  echo "check-rustc-api: the rustc API may only be used in the driver, rb.rs, lower/ and diagnostics/" >&2
  echo "(see docs/maintainers/toolchain-bump.md)" >&2
  exit 1
fi
echo "check-rustc-api: ok"

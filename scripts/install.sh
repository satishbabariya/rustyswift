#!/usr/bin/env bash
# Build rustyswift from this checkout and install it.
#
#   scripts/install.sh [--prefix DIR]   install into DIR/<version>/ (default DIR: ~/.rustyswift),
#                                       link DIR/bin/{rustyswift,rustyswiftc}, link the toolchain
#                                       and smoke-test with `rustyswift setup`
#   scripts/install.sh --dest DIR       write only the bare layout into DIR (used by package.sh)
#
# Layout of an install:
#   bin/rustyswift bin/rustyswiftc  lib/rustyswift/librustyswift_rt.rlib  lib/rustyswift/core-<key>/
#   lib/rustyswift/mt/ (the threaded runtime and its core-mt-<key>/)  TOOLCHAIN
#   [toolchain -> rustup sysroot]   (core-<key>: the standard library's RustySwift part, stdlib/)
# Nothing in it refers back to this checkout, so the checkout can be moved or deleted afterwards.
set -euo pipefail
cd "$(dirname "$0")/.."

prefix="${RUSTYSWIFT_HOME:-$HOME/.rustyswift}"
dest=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) prefix="$2"; shift 2 ;;
    --dest) dest="$2"; shift 2 ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "install.sh: unknown argument $1" >&2; exit 2 ;;
  esac
done

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
toolchain=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)
[[ -n "$version" && -n "$toolchain" ]] || { echo "install.sh: cannot read version/toolchain" >&2; exit 1; }

command -v rustup >/dev/null || { echo "install.sh: rustup is required (https://rustup.rs)" >&2; exit 1; }
# Building rustyswiftc needs rustc-dev; rust-toolchain.toml lists the components.
rustup toolchain install "$toolchain" --profile minimal -c rustc-dev,llvm-tools-preview,rust-src >&2

echo "building rustyswift $version with $toolchain" >&2
target_dir=$(cargo +"$toolchain" metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
# The runtime rlib is built by rustyswiftc's build script; its OUT_DIR is in cargo's JSON messages.
messages=$(cargo +"$toolchain" build --release --locked -p rustyswiftc -p rustyswift --message-format=json-render-diagnostics)
out_dir=$(printf '%s\n' "$messages" | grep '"reason":"build-script-executed"' | grep -E '"package_id":"([^"]*[/#])?rustyswiftc[#@ ]' \
  | sed -n 's/.*"out_dir":"\([^"]*\)".*/\1/p' | tail -1)
rt="$out_dir/rt/librustyswift_rt.rlib"
[[ -f "$rt" ]] || { echo "install.sh: cannot find the runtime rlib (looked for $rt)" >&2; exit 1; }

exe=""; [[ "${OS:-}" == "Windows_NT" ]] && exe=".exe"
root="${dest:-$prefix/$version}"
rm -rf "$root"
mkdir -p "$root/bin" "$root/lib/rustyswift"
cp "$target_dir/release/rustyswiftc$exe" "$target_dir/release/rustyswift$exe" "$root/bin/"
cp "$rt" "$root/lib/rustyswift/"
# The runtime with the threaded executor (`--threads N`), built beside it.
mkdir -p "$root/lib/rustyswift/mt"
cp "$out_dir/rt/mt/librustyswift_rt.rlib" "$root/lib/rustyswift/mt/"
# The standard library's RustySwift part (stdlib/*.swift), compiled by the installed rustyswiftc
# into lib/rustyswift/core-<key>/; otherwise the first compile would build it.
"$root/bin/rustyswiftc$exe" --build-core > /dev/null
"$root/bin/rustyswiftc$exe" --build-core --threads auto > /dev/null
echo "$toolchain" > "$root/TOOLCHAIN"
echo "installed rustyswift $version into $root" >&2
[[ -n "$dest" ]] && exit 0

mkdir -p "$prefix/bin"
for b in rustyswift rustyswiftc; do ln -sfn "../$version/bin/$b$exe" "$prefix/bin/$b$exe"; done
# Links $root/toolchain to the rustup sysroot and compiles a hello world.
RUSTYSWIFT_NO_PATH_HINT=1 "$root/bin/rustyswift" setup
case ":$PATH:" in *":$prefix/bin:"*) ;; *) echo "add rustyswift to your PATH:  export PATH=\"$prefix/bin:\$PATH\"" >&2 ;; esac

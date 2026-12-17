#!/usr/bin/env bash
# Build a release tarball for the current target:
#   dist/rustyswift-<version>-<target>.tar.gz   containing   rustyswift-<version>-<target>/{bin,lib,TOOLCHAIN,README.md}
# Install it with `rustyswift setup --bundle <tarball>` (or unpack it and run `bin/rustyswift setup`).
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
toolchain=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)
rustup toolchain install "$toolchain" --profile minimal -c rustc-dev,llvm-tools-preview,rust-src >&2
target=$(rustup run "$toolchain" rustc -vV | sed -n 's/^host: //p')
name="rustyswift-$version-$target"

rm -rf "dist/$name" "dist/$name.tar.gz"
scripts/install.sh --dest "dist/$name"
cp README.md "dist/$name/"
# Strip the release binaries' symbol tables; rustyswiftc's rpaths are kept.
strip "dist/$name/bin/rustyswift" "dist/$name/bin/rustyswiftc" 2>/dev/null || true
tar -C dist -czf "dist/$name.tar.gz" "$name"
if command -v sha256sum >/dev/null; then (cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
else (cd dist && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256"); fi
echo "dist/$name.tar.gz"

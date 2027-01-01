#!/bin/sh
# Builds dist/rusty-emoji-<version>-linux-<machine>.tar.gz.
#
#     packaging/build-tar.sh
#
# Needs python3 on top of what the program itself needs. Qt and LayerShellQt are not in the archive, because
# every Plasma desktop has them. They must not be older than here, so build it on the oldest supported system.
set -eu
umask 022

project=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$project"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=rusty-emoji-$version-linux-$(uname -m)

cargo build --release --locked

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/$name
install -D -m 755 "${CARGO_TARGET_DIR:-target}/release/rusty-emoji" "$root/rusty-emoji"
install -m 755 tools/install-local.sh "$root/install.sh"
install -m 644 packaging/rusty-emoji.desktop README.md LICENSE "$root"
install -D -m 644 docs/screenshot.png "$root/docs/screenshot.png"
python3 packaging/licences.py "$root/THIRD-PARTY-LICENCES.txt"

mkdir -p dist
tar --create --gzip --file "dist/$name.tar.gz" --directory "$work" --owner=0 --group=0 --numeric-owner "$name"
echo "Wrote dist/$name.tar.gz"

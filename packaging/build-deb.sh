#!/bin/sh
# Builds dist/rusty-emoji_<version>_<system>_<architecture>.deb for the system it runs on.
#
#     packaging/build-deb.sh
#
# Needs dpkg-dev and python3 on top of what the program itself needs. The package names come from this
# system's libraries, so build it on the oldest release it is meant for. DEBFULLNAME and DEBEMAIL set the
# maintainer.
set -eu
umask 022

project=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$project"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
architecture=$(dpkg --print-architecture)
system=$(. /etc/os-release && echo "$ID${VERSION_ID:-}")
# "~" sorts before everything else, so 1.0.0~rc.1 is older than 1.0.0, and a system upgrade brings the
# package of the newer system.
package_version=$(echo "$version" | sed 's/-/~/')~$system
maintainer="${DEBFULLNAME:-rusty-emoji} <${DEBEMAIL:-noreply@rusty-emoji.invalid}>"

cargo build --release --locked

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root
doc=$root/usr/share/doc/rusty-emoji
install -D -m 755 "${CARGO_TARGET_DIR:-target}/release/rusty-emoji" "$root/usr/bin/rusty-emoji"
install -D -m 644 packaging/rusty-emoji.desktop "$root/usr/share/applications/rusty-emoji.desktop"
mkdir -p "$doc" "$root/DEBIAN"
python3 packaging/licences.py "$doc/copyright"
chmod 644 "$doc/copyright"

# dpkg-shlibdeps insists on a source package.
mkdir "$work/debian"
printf 'Source: rusty-emoji\n\nPackage: rusty-emoji\nArchitecture: any\n' >"$work/debian/control"
libraries=$(cd "$work" && dpkg-shlibdeps -O root/usr/bin/rusty-emoji | sed -n 's/^shlibs:Depends=//p')

cat >"$root/DEBIAN/control" <<CONTROL
Package: rusty-emoji
Version: $package_version
Architecture: $architecture
Maintainer: $maintainer
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f 1)
Depends: $libraries, libqt6waylandclient6, fonts-noto-color-emoji
Recommends: kwin-wayland
Section: utils
Priority: optional
Homepage: https://github.com/solariz/rusty-emoji
Description: fast emoji picker for KDE Plasma
 Opens within milliseconds, finds emojis in English and German, and inserts
 them into the window you came from. Nothing keeps running afterwards.
 .
 Needs KDE Plasma 6.6 or newer on Wayland.
CONTROL

mkdir -p dist
package=dist/rusty-emoji_${version}_${system}_$architecture.deb
# Debian and Ubuntu have different defaults for the compression, and both know xz.
dpkg-deb -Zxz --root-owner-group --build "$root" "$package"
echo "Install it with: sudo apt install ./$package"

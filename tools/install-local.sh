#!/bin/sh
# Registers the program in this folder for the current user, without root:
#
#     tools/install-local.sh            adds the menu entry
#     tools/install-local.sh --remove   removes it
#
# It works with the release build of the source code, and as install.sh in the downloaded archive.
#
# KWin lets a program press keys only if its .desktop file asks for that and names the program's full path.
# So run this again after moving the folder.
set -eu

folder=$(cd "$(dirname "$0")" && pwd -P)
if [ -f "$folder/rusty-emoji.desktop" ]; then
    program=$folder/rusty-emoji
    template=$folder/rusty-emoji.desktop
else
    project=$(dirname "$folder")
    program=$project/target/release/rusty-emoji
    template=$project/packaging/rusty-emoji.desktop
fi
applications=${XDG_DATA_HOME:-$HOME/.local/share}/applications
entry=$applications/rusty-emoji.desktop

if [ "${1:-}" = --remove ]; then
    rm -f "$entry"
    echo "Removed $entry"
else
    [ -x "$program" ] || { echo "There is no $program. Build it first: cargo build --release" >&2; exit 1; }
    case $program in
        *[!A-Za-z0-9/._+-]*) echo "The path must not contain spaces or special characters: $program" >&2; exit 1 ;;
    esac
    mkdir -p "$applications"
    sed "s|^Exec=.*|Exec=$program|" "$template" >"$entry"
    echo "Wrote $entry"
fi
kbuildsycoca6 2>/dev/null

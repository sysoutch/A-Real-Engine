#!/bin/sh
# Packs the editor for Linux, with all it needs to export games, into
# dist/installer/a-real-engine-<version>-linux-x86_64.tar.xz:
#   installer/linux.sh             builds the editor and the player for Linux first
#   installer/linux.sh --pack      packs what is there
# The player for Linux comes along. The editor downloads the others when somebody
# exports with them: they are files of their own in a release, and players.json has their
# checksums. The ones for browsers and Windows have to be there already, packed in
# dist/players by installer/pack_players.mjs. The one with fast JavaScript is packed here.
# Needs Node.js for the licenses. Nothing is uploaded.
#
# A program for Linux needs a C library that is at least as new as the one it
# was built with. So releases are built on an old system (.github/workflows/build.yml).
set -eu
cd "$(dirname "$0")/.."

fail() {
    echo "$1" >&2
    exit 1
}

if [ "${1:-}" != --pack ]; then
    installer/players.sh linux
    installer/players.sh editor
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=a-real-engine
work=target/linux_package
rm -rf "$work"
mkdir -p "$work/$name" dist/installer
to=$work/$name

for file in linux_editor/real_editor linux_editor/real_mcp linux_player/real_player \
    linux_player/real_player_fast players/players.json; do
    [ -f "dist/$file" ] || fail "dist/$file is missing. installer/players.sh makes the players, and installer/pack_players.mjs packs them."
done
node installer/pack_players.mjs dist/players linux-fast=dist/linux_player/real_player_fast
for player in web windows windows-fast linux-fast; do
    grep -q "\"$player\"" dist/players/players.json || fail "dist/players/players.json has no $player."
done
cp dist/linux_editor/real_editor dist/linux_editor/real_mcp "$to/"
mkdir "$to/linux_player"
cp dist/linux_player/real_player "$to/linux_player/"
cp dist/players/players.json "$to/"
chmod 755 "$to/real_editor" "$to/real_mcp" "$to/linux_player/real_player"

# What only builds for tests may have: another place to get updates from.
if grep -rqaF REAL_TEST_ "$to" dist/linux_player; then
    fail "This accepts updates from a test server and must not be given away."
fi
if [ -n "${HOME:-}" ] && [ "$HOME" != / ] && grep -rlaF "$HOME/" "$to" dist/linux_player; then
    fail "These files contain $HOME and must not be given away."
fi

# The licenses ask that their texts come along.
node installer/licenses.mjs "$to/licenses.txt" x86_64-unknown-linux-gnu
cp LICENSE "$to/license.txt"
cp installer/linux/icon.png "$to/icon.png"
cp installer/linux/menu.sh installer/linux/README.txt "$to/"
chmod 755 "$to/menu.sh"

file=dist/installer/$name-$version-linux-x86_64.tar.xz
# The editor and the player contain the same engine. With a window this large, xz
# finds it again in the other program and stores it once. Unpacking takes as much memory.
# Without the name of whoever packs it.
tar --owner=0 --group=0 --numeric-owner --sort=name -C "$work" -cf "$work/$name.tar" "$name"
xz --threads=1 --lzma2=preset=4,dict=256MiB --stdout "$work/$name.tar" >"$file"
rm "$work/$name.tar"
(cd dist/installer && sha256sum "$(basename "$file")" >"$(basename "$file").sha256")
ls -lh "$file"

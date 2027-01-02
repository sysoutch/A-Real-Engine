#!/bin/sh
# Builds on Linux what the editor needs to export games to give away:
#   installer/players.sh web        for browsers, into dist/web_player
#   installer/players.sh windows    for Windows, into dist/windows_player
#   installer/players.sh linux      for Linux, into dist/linux_player
#   installer/players.sh            all of them
# and the editor itself, for installer/linux.sh:
#   installer/players.sh editor     into dist/linux_editor
# An editor that was built from source finds them there. Build them again after
# changes to the engine. On Windows, web\build.ps1 -Player makes the first one.
#
# Needs Rust from rustup. For browsers also wasm-bindgen in the version of
# Cargo.lock, and the .NET SDK if games have C# scripts. For Windows the
# compiler of MinGW-w64 (mingw-w64-gcc on Arch, gcc-mingw-w64-x86-64 on Debian
# and Ubuntu).
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)

fail() {
    echo "$1" >&2
    exit 1
}

# The part of the Rust library for a system, if it is not there yet.
library() {
    [ -d "$(rustc --print target-libdir --target "$1")" ] && return
    command -v rustup >/dev/null || fail "Rust has no library for $1. Install Rust with rustup."
    rustup target add "$1"
}

# What `build` makes.
programs="-p real_runtime --bin real_player"

# Builds the player for a system, with more flags for the compiler after it.
# Programs remember where their source files were. The names of the folders are
# replaced, because the user's name is in them. Other flags mean other program
# files, so these builds have a folder of their own.
build() {
    system=$1
    shift
    flags="--remap-path-prefix=$HOME=home$(printf '\037')--remap-path-prefix=$root=engine"
    for flag in "$@"; do
        flags="$flags$(printf '\037')$flag"
    done
    library "$system"
    small=
    [ "$system" != wasm32-unknown-unknown ] || small="--config web/small.toml"
    # shellcheck disable=SC2086 # several words, or none
    CARGO_ENCODED_RUSTFLAGS="$flags" cargo build $small --locked --release $programs \
        --target "$system" --target-dir target/players
}

# Lua and JavaScript are written in C, whose compiler has a flag of its own for
# the names of folders. The quotes are for folders with spaces.
hide_folders_in_c() {
    export CC_SHELL_ESCAPED_FLAGS=1
    export "CFLAGS_$(echo "$1" | tr - _)='-ffile-prefix-map=$HOME=home' '-ffile-prefix-map=$root=engine'"
}

# Stops if a file contains the user's folder, and must not be given away.
# MinGW writes _ instead of / and other signs into the names of its symbols.
check() {
    symbol=$(printf '%s/' "$HOME" | tr -c 'A-Za-z0-9' _)
    for file in "$@"; do
        if grep -qaF -e "$HOME/" -e "$symbol" "$file"; then
            fail "$file contains $HOME and must not be given away."
        fi
        ls -lh "$file"
    done
}

web() {
    wanted=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
    found=$(wasm-bindgen --version 2>/dev/null | cut -d ' ' -f 2) || true
    [ "$found" = "$wanted" ] || fail "wasm-bindgen $wanted is needed, and this is ${found:-none}. \
Install it: cargo install wasm-bindgen-cli --version $wanted --locked"
    build wasm32-unknown-unknown
    mkdir -p dist/web_player
    wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
        --out-dir dist/web_player --out-name game \
        target/players/wasm32-unknown-unknown/release/real_player.wasm
    check dist/web_player/game.js dist/web_player/game_bg.wasm
    # .NET without an SDK has the command too.
    if [ -n "$(dotnet --list-sdks 2>/dev/null)" ]; then
        csharp
    else
        echo "Without the .NET SDK, games with C# scripts cannot be exported for browsers."
    fi
}

# .NET for browsers, for games with C# scripts, as Microsoft made it.
csharp() {
    dotnet restore web/dotnet/dotnet.csproj --verbosity quiet ||
        fail ".NET for browsers could not be fetched."
    version=$(sed -n 's/.*Version="\[\([^]]*\)\]".*/\1/p' web/dotnet/dotnet.csproj)
    from=${NUGET_PACKAGES:-$HOME/.nuget/packages}/microsoft.netcore.app.runtime.mono.browser-wasm/$version
    native=$from/runtimes/browser-wasm/native
    to=dist/web_player/csharp
    mkdir -p "$to/libraries"
    cp "$from/LICENSE.TXT" "$from/THIRD-PARTY-NOTICES.TXT" "$native/dotnet.js" \
        "$native/dotnet.runtime.js" "$native/dotnet.native.js" "$native/dotnet.native.wasm" "$to/"
    cp "$native/System.Private.CoreLib.dll" "$to/libraries/"
    for library in "$from"/runtimes/browser-wasm/lib/net10.0/*.dll; do
        case "$library" in
            */Microsoft.VisualBasic*) ;;
            *) cp "$library" "$to/libraries/" ;;
        esac
    done
}

windows() {
    command -v x86_64-w64-mingw32-gcc >/dev/null ||
        fail "The compiler for Windows is missing: install mingw-w64-gcc (Arch) or gcc-mingw-w64-x86-64 (Debian, Ubuntu)."
    hide_folders_in_c x86_64-pc-windows-gnu
    # With the libraries of the compiler inside, which Windows does not have, and
    # with room for drivers that translate shaders (see real_runtime/build.rs).
    build x86_64-pc-windows-gnu -Ctarget-feature=+crt-static -Clink-arg=-Wl,--stack,16777216
    program=target/players/x86_64-pc-windows-gnu/release/real_player.exe
    if x86_64-w64-mingw32-objdump -p "$program" | grep -iE 'DLL Name: (libgcc|libwinpthread|libstdc)'; then
        fail "$program needs a library that Windows does not have."
    fi
    mkdir -p dist/windows_player
    # There is no finished V8 for this compiler, so the one with fast JavaScript is
    # only in the downloaded editor, from the build on Windows.
    # The names of its symbols contain the user's folder, and nobody needs them.
    x86_64-w64-mingw32-strip -o dist/windows_player/real_player.exe "$program"
    check dist/windows_player/real_player.exe
}

linux() {
    here=$(rustc -vV | sed -n 's/^host: //p')
    hide_folders_in_c "$here"
    build "$here"
    mkdir -p dist/linux_player
    # Without the names of their functions, which nobody needs.
    strip -o dist/linux_player/real_player "target/players/$here/release/real_player"
    check dist/linux_player/real_player
    # The larger one that compiles JavaScript, with V8. On its own, because a build
    # has one kind of JavaScript for all its programs. V8 comes without debug names.
    programs="-p real_runtime --bin real_player_fast --features real_runtime/v8"
    build "$here"
    strip -o dist/linux_player/real_player_fast "target/players/$here/release/real_player_fast"
    check dist/linux_player/real_player_fast
}

editor() {
    here=$(rustc -vV | sed -n 's/^host: //p')
    hide_folders_in_c "$here"
    programs="-p real_editor -p real_mcp"
    build "$here"
    mkdir -p dist/linux_editor
    for program in real_editor real_mcp; do
        strip -o "dist/linux_editor/$program" "target/players/$here/release/$program"
        check "dist/linux_editor/$program"
    done
}

case "${1:-all}" in
    editor) editor ;;
    web) web ;;
    windows) windows ;;
    linux) linux ;;
    all)
        web
        windows
        linux
        ;;
    *) fail "usage: installer/players.sh [web|windows|linux|editor]" ;;
esac

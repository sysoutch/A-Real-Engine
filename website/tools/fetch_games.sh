#!/bin/sh
# Runs on the server during a deploy: fetch_games.sh <new website> <website that is online>
# Gives the new website the programs of its games. play/games.txt names their versions, which
# are the start of each file's SHA-256. What the server has is linked, the rest comes
# from GitHub. The versions of the website before stay too, for pages that are still open,
# except of games that the new website has taken away.
# A game that cannot be fetched stops nothing: visitors then load it from GitHub.
new=$1 online=$2
source=https://sysoutch.github.io/A-Real-Engine-Games

is_right() { # file, version
    [ -f "$1" ] && case $(sha256sum < "$1") in "$2"*) true ;; *) false ;; esac
}

take() { # game, version
    to=$new/play/$1/$2.wasm
    is_right "$to" "$2" && return
    if is_right "$online/play/$1/$2.wasm" "$2"; then
        ln "$online/play/$1/$2.wasm" "$to" 2>/dev/null || cp "$online/play/$1/$2.wasm" "$to"
        return
    fi
    [ "$3" = kept ] && return
    if command -v curl > /dev/null; then
        curl -fsS --compressed --retry 2 --connect-timeout 10 --max-time 180 -o "$to.part" "$source/$1/$2.wasm"
    else
        wget -q -T 60 -t 3 -O "$to.part" "$source/$1/$2.wasm"
    fi
    if is_right "$to.part" "$2"; then
        chmod 644 "$to.part" && mv "$to.part" "$to" && echo "fetched $1"
    else
        rm -f "$to.part"
        echo "could not fetch $1, visitors load it from GitHub"
    fi
}

while read -r game version; do
    [ -n "$version" ] && take "$game" "$version"
done < "$new/play/games.txt"
if [ -f "$online/play/games.txt" ]; then
    while read -r game version; do
        [ -n "$version" ] && grep -q "^$game " "$new/play/games.txt" && take "$game" "$version" kept
    done < "$online/play/games.txt"
fi
exit 0

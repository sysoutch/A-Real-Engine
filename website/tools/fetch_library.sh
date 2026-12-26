#!/bin/sh
# Runs on the server every hour, as the user www-data: fetch_library.sh <folder>
# Brings the asset library from GitHub when something changed there. The new files are
# put online all at once, by turning the link <folder>/online to them. If anything goes
# wrong, the library that is online stays.
folder=$1
source=sysoutch/A-Real-Engine-Assets
get() { curl -fsSL --retry 2 --connect-timeout 10 --max-time 600 "$@"; }

commit=$(get -H 'Accept: application/vnd.github.sha' "https://api.github.com/repos/$source/commits/main") || exit 1
case $commit in *[!0-9a-f]* | '') echo "GitHub named no version"; exit 1 ;; esac
new=$folder/$commit
before=$(readlink "$folder/online")
[ "$before" = "$commit" ] && exit 0

rm -rf "$new" "$folder/part.tgz"
mkdir "$new" &&
    get -o "$folder/part.tgz" "https://codeload.github.com/$source/tar.gz/$commit" &&
    tar -xzf "$folder/part.tgz" -C "$new" --strip-components=1 --no-same-owner &&
    grep -q '"format": *1' "$new/index.json" && [ -d "$new/entries" ]
is_good=$?
rm -f "$folder/part.tgz"
if [ $is_good != 0 ]; then
    rm -rf "$new"
    echo "the library could not be fetched"
    exit 1
fi
chmod -R u=rwX,go=rX "$new"
ln -sfn "$commit" "$folder/online.new" && mv -T "$folder/online.new" "$folder/online" || exit 1
echo "library: $commit"
# The one before stays for pages that are still open.
for old in "$folder"/*/; do
    name=$(basename "$old")
    case $name in "$commit" | "$before" | online) ;; *) rm -rf "${folder:?}/$name" ;; esac
done

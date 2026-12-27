#!/bin/sh
# Puts the page together: its files, the code of the wallpapers and the GIFs.  Usage: docs/web/build.sh <folder>
# To see it: docs/web/build.sh /tmp/site && python3 -m http.server -d /tmp/site
set -eu
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
cp -r docs/web/. docs/gif "$out/"
rm "$out/build.sh" "$out/release.test.js"
# Only what the page draws: the effects.
for f in wallpapers/*/*.glsl gallery/*/*.glsl; do
  mkdir -p "$out/$(dirname "$f")"
  cp "$f" "$out/$f"
done

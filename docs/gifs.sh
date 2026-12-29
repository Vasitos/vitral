#!/bin/sh
# Makes the GIFs of the README from the wallpapers in this repository.  Usage: docs/gifs.sh   Needs ffmpeg.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p docs/gif
# gif <wallpaper> <mode> <starting second> <width>: 4 seconds, 15 frames per second.
gif() {
  mkdir "$tmp/$1"
  target/release/vitral snapshot "./wallpapers/$1" "$tmp/$1" "$2" "$(($3 + 4))"
  ffmpeg -nostdin -v error -y -framerate 15 -start_number "$(($3 * 15 + 1))" -i "$tmp/$1/%04d.png" -vf \
    "scale=$4:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" \
    "docs/gif/$1.gif"
  rm -r "$tmp/$1"
}
# Three at a time, so the computer stays usable.
gif moonlit-pier rest 2 720 & gif crimson-field rest 2 480 & gif giants-shore rest 2 480 & wait
gif lantern-alley music 2 480 & gif lost-falls rest 2 480 & gif rainy-attic rest 2 480 & wait

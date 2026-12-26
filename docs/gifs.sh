#!/bin/sh
# Makes the GIFs of the README from the wallpapers in this repository.  Usage: docs/gifs.sh   Needs ffmpeg.
set -eu
cd "$(dirname "$0")/.."
# The date comes out in English.
export LC_ALL=C.UTF-8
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
gif lake music 2 800 & gif comet energy 2 480 & gif cyberpunk music 2 480 & wait
gif city music 2 480 & gif shrine music 2 480 & gif jellyfish music 2 480 & wait
gif black-hole music 2 480 & gif koi rest 2 480 & gif tide rest 2 480 & wait
gif window rest 2 480
# The valley goes through a whole day: too many colors for a single palette.
for n in $(seq 0 59); do
  cp -r wallpapers/valley "$tmp/valley"
  sed -i "s/^event/settings = { moment = $(awk "BEGIN { printf \"%.2f\", (5 + $n * 0.4) % 24 }") }\nevent/" "$tmp/valley/wallpaper.toml"
  target/release/vitral snapshot "$tmp/valley" "$tmp/day$(printf %02d "$n").png" rest 3
  rm -r "$tmp/valley"
done
ffmpeg -nostdin -v error -y -framerate 12 -i "$tmp/day%02d.png" -vf \
  "scale=480:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=single[p];[b][p]paletteuse=new=1:dither=bayer:bayer_scale=4" docs/gif/valley.gif

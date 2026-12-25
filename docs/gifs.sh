#!/bin/sh
# Hace los GIF del README con los fondos de este repositorio.  Uso: docs/gifs.sh   Necesita ffmpeg.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p docs/gif
# gif <fondo> <modo> <segundo donde empieza> <ancho>: 4 segundos, 15 cuadros por segundo.
gif() {
  mkdir "$tmp/$1"
  target/release/vitral foto "./fondos/$1" "$tmp/$1" "$2" "$(($3 + 4))"
  ffmpeg -nostdin -v error -y -framerate 15 -start_number "$(($3 * 15 + 1))" -i "$tmp/$1/%04d.png" -vf \
    "scale=$4:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" \
    "docs/gif/$1.gif"
  rm -r "$tmp/$1"
}
# De a tres, para no trabar el equipo.
gif lago musica 2 800 & gif cometa energia 2 480 & gif cyberpunk musica 2 480 & wait
gif ciudad musica 2 480 & gif santuario musica 2 480 & gif medusas musica 2 480 & wait
gif agujero-negro musica 2 480

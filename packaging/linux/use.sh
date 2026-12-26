#!/bin/sh
# The second half of test.sh: uses the installed Vitral on a virtual Wayland desktop and takes screenshots.
set -eu
HOME=/home/person
XDG_RUNTIME_DIR=$(mktemp -d)
export HOME XDG_RUNTIME_DIR WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1
echo 'output * resolution 1280x720' > "$HOME/sway"
# A copy, because some distributions give the original a permission that containers do not allow.
cp "$(command -v sway)" "$HOME/desktop"
"$HOME/desktop" -c "$HOME/sway" > "$HOME/sway.log" 2>&1 &
for _ in 1 2 3 4 5 6 7 8 9 10; do
  [ -z "$(find "$XDG_RUNTIME_DIR" -name 'wayland-?')" ] || break
  sleep 1
done
cat "$HOME/sway.log"
WAYLAND_DISPLAY=$(basename "$(find "$XDG_RUNTIME_DIR" -name 'wayland-?' | head -1)")
export WAYLAND_DISPLAY

test "$(vitral list | wc -l)" = 11
test "$(find "$HOME/.local/share/vitral/pieces" -mindepth 1 -maxdepth 1 | wc -l)" = 14
# The gallery of this same version, from the disk.
VITRAL_GALLERY="file://$PWD/gallery"
export VITRAL_GALLERY
for w in $(vitral gallery | cut -d: -f1); do vitral get "$w"; done
test "$(vitral list | wc -l)" = $((11 + $(grep -c '^id = ' gallery/index.toml)))
for w in $(vitral list); do vitral snapshot "$w" "$HOME/$w.png" music 1; done

# The wallpaper on the desktop, and the panel on top.
grim screenshots/before.png
vitral &
engine=$!
sleep 6
grim screenshots/wallpaper.png
vitral-panel &
panel=$!
sleep 8
grim screenshots/panel.png
kill -0 $engine $panel
kill $engine $panel
if cmp screenshots/before.png screenshots/wallpaper.png || cmp screenshots/wallpaper.png screenshots/panel.png; then
  echo 'The wallpaper or the panel does not show' >&2
  exit 1
fi

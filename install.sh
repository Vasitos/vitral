#!/bin/sh
# Installs Vitral for your user and starts it with the session.  install.sh --uninstall  removes it.
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin/vitral"
engine="$HOME/.local/lib/vitral/engine"
panel="$HOME/.local/bin/vitral-panel"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
settings="${XDG_CONFIG_HOME:-$HOME/.config}"
menu="$data/applications/vitral.desktop"
icon="$data/icons/hicolor/scalable/apps/vitral.svg"
type="$data/mime/packages/vitral.xml"
service="$settings/systemd/user/vitral.service"
extension="$data/gnome-shell/extensions/vitral@vasitos.github.io"

# So the menu, the icons and the .vitral files show up without logging out.
refresh() {
  for order in "update-mime-database $data/mime" "update-desktop-database $data/applications" kbuildsycoca6; do
    if command -v "${order%% *}" > /dev/null; then $order > /dev/null 2>&1 || true; fi
  done
  # Plasma only looks for new icons when told to.
  gdbus emit --session --object-path /KIconLoader --signal org.kde.KIconLoader.iconChanged 0 2> /dev/null || true
}

if [ "${1:-}" = --uninstall ]; then
  systemctl --user disable --now vitral.service || true
  rm -f "$bin" "$engine" "$panel" "$menu" "$icon" "$type" "$service"
  rm -rf "$extension"
  systemctl --user daemon-reload
  refresh
  echo "Done. Your wallpapers and pieces are still in $data/vitral"
  exit
fi

# The download already has the programs; from the source code they have to be built.
programs=programs
if [ ! -d "$programs" ]; then
  # With low priority: building must not get in the way of what you are doing.
  nice -n 10 cargo build --release --workspace
  programs=target/release
fi

# It used to be called tapiz: this takes what is yours to the new name and removes the old program.
if [ -e "$settings/systemd/user/tapiz.service" ]; then
  systemctl --user disable --now tapiz.service || true
  rm -f "$settings/systemd/user/tapiz.service" "$HOME/.local/bin/tapiz" "$HOME/.local/bin/tapiz-panel" \
    "$data/applications/tapiz-panel.desktop" "$data/icons/hicolor/scalable/apps/tapiz-panel.svg"
fi
for d in "$data" "$settings" "${XDG_CACHE_HOME:-$HOME/.cache}"; do
  if [ -d "$d/tapiz" ] && [ ! -e "$d/vitral" ]; then mv "$d/tapiz" "$d/vitral"; fi
done

mkdir -p "$(dirname "$service")" "$(dirname "$menu")" "$(dirname "$bin")"
# The program is called “engine” and “vitral” links to it: with “vitral” in its name, the Plasma search shows the
# wallpaper as one more window of the app.
install -Dm755 "$programs/vitral" "$engine"
ln -sf "$engine" "$bin"
# Its name until 0.1.0.
rm -f "$(dirname "$engine")/motor"
install -Dm755 "$programs/vitral-panel" "$panel"
install -Dm644 panel/vitral.svg "$icon"
install -Dm644 panel/vitral.xml "$type"
# With the full path: the menu may not know ~/.local/bin.
sed "s|^Exec=.*|Exec=\"$panel\" %f|" panel/vitral.desktop > "$menu"
refresh
case "${XDG_CURRENT_DESKTOP:-}" in *GNOME*)
  new=
  [ -d "$extension" ] || new=1
  mkdir -p "$extension"
  cp gnome/* "$extension/"
  gsettings set org.gnome.shell disable-user-extensions false
  # GNOME only finds new extensions when the session starts.
  gnome-extensions enable vitral@vasitos.github.io 2> /dev/null || [ -n "$new" ]
esac
# This wallpaper is drawn the first time: its images are not in git.
[ -e wallpapers/comet/jump.tpz ] || python3 wallpapers/comet/draw.py "$bin"
# Moves what 0.1.0 installed to the new names, so the next lines find it.
"$bin" list > /dev/null
# The ones that come with Vitral carry a mark: the editor opens them as a copy, because they are replaced here.
"$bin" bundled wallpapers "$data/vitral/wallpapers"
"$bin" bundled pieces "$data/vitral/pieces"
# `private/` is for wallpapers that cannot be published: it is not in git.
[ ! -x private/prepare.sh ] || VITRAL="$bin" private/prepare.sh
[ ! -d private ] || "$bin" bundled private "$data/vitral/wallpapers"
sed "s|^ExecStart=.*|ExecStart=%h/.local/bin/vitral|" vitral.service > "$service"
systemctl --user daemon-reload
systemctl --user enable vitral.service
systemctl --user restart vitral.service
sleep 3
if ! systemctl --user is-active --quiet vitral.service; then
  echo "Vitral is installed, but the wallpaper did not start. The reason: journalctl --user -u vitral.service -n 20" >&2
  exit 1
fi
echo "Done: Vitral is on your screen and will start with your session. In the application menu, “Vitral” opens the panel."

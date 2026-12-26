#!/bin/bash
# Uses the installed Vitral in a GNOME without a screen, with two monitors. As root, in a clean Fedora container.
set -eu
cd "$(dirname "$0")"
PROBE=$(mktemp -d) HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d)
export PROBE HOME XDG_RUNTIME_DIR XDG_CURRENT_DESKTOP=GNOME LIBGL_ALWAYS_SOFTWARE=1
cp -rT gnome-probe /usr/share/gnome-shell/extensions/probe@vitral

# GNOME asks the system who is sitting at the computer: here a stand-in answers, in a bus where nothing else can start.
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system"
cat > "$PROBE/bus.conf" << EOF
<busconfig>
  <listen>$DBUS_SYSTEM_BUS_ADDRESS</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/>
  </policy>
</busconfig>
EOF
dbus-daemon --config-file="$PROBE/bus.conf" --nofork &
sleep 1
eval "$(dbus-launch --sh-syntax)"
python3 -m dbusmock --system --template logind > /dev/null 2>&1 &
trap 'kill $(jobs -p) "$DBUS_SESSION_BUS_PID" 2> /dev/null || true' EXIT
sleep 1

gsettings set org.gnome.shell enabled-extensions "['vitral@vasitos.github.io', 'probe@vitral']"
gnome-shell --headless --wayland-display wayland-gnome --virtual-monitor 1280x720 --virtual-monitor 1024x768 > "$PROBE/log" 2>&1 &
export WAYLAND_DISPLAY=wayland-gnome
wait_for() {
  for _ in $(seq 200); do [ ! -e "$1" ] || return 0; sleep .2; done
  cat "$PROBE/log"
  echo "$1 did not appear" >&2
  exit 1
}
wait_for "$XDG_RUNTIME_DIR/vitral-windows"
vitral &
wait_for "$PROBE/result"
[ ! -e "$PROBE/gnome.png" ] || cp "$PROBE/gnome.png" ../../screenshots/
cat "$PROBE/result"
[ "$(cat "$PROBE/result")" = ok ]

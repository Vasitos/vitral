#!/bin/sh
# Installs the package of this distribution, uses it as a person would, and removes it. Run as root in a clean container.
set -eux
cd "$(dirname "$0")/../.."
. /etc/os-release
export LC_ALL=C.UTF-8
# `desktop` is what a person would already have: a graphics driver and a Wayland desktop.
case $ID in
  debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q
    install="apt-get install -qy $PWD/vitral-linux-x86_64.deb"
    desktop="apt-get install -qy --no-install-recommends sway grim libgl1-mesa-dri"
    remove="apt-get purge -qy vitral" ;;
  fedora)
    install="dnf install -qy ./vitral-linux-x86_64.rpm"
    desktop="dnf install -qy --setopt=install_weak_deps=False sway grim mesa-dri-drivers mesa-libEGL dejavu-sans-fonts util-linux"
    remove="dnf remove -qy vitral" ;;
  arch)
    pacman -Syu --noconfirm --noprogressbar > /dev/null
    install="pacman -U --noconfirm --noprogressbar ./vitral-linux-x86_64.pkg.tar.zst"
    desktop="pacman -S --noconfirm --noprogressbar sway grim mesa ttf-dejavu"
    remove="pacman -R --noconfirm vitral" ;;
esac

$install > /dev/null
# Everything the programs open is there with nothing else installed.
for p in /usr/lib/vitral/engine /usr/bin/vitral-panel; do
  if ldd "$p" | grep 'not found'; then exit 1; fi
done
for l in libEGL.so.1 libwayland-client.so.0 libwayland-egl.so.1 libxkbcommon.so.0; do ldconfig -p | grep -q "$l"; done
for c in pw-record fc-match gio xdg-open curl; do command -v "$c"; done
test -s /usr/lib/systemd/user/vitral.service
$desktop > /dev/null

# From here on, as a normal person: some desktops refuse to run as root.
useradd -m person
mkdir -p screenshots
chown person screenshots
runuser -u person -- sh -eux packaging/linux/use.sh
if [ "$ID" = fedora ]; then
  dnf install -qy --setopt=install_weak_deps=False gnome-shell mesa-libgbm dbus-daemon dbus-x11 python3-dbusmock python3-gobject gtk4 > /dev/null
  packaging/linux/gnome.sh
fi

$remove
for f in /usr/bin/vitral /usr/bin/vitral-panel /usr/lib/vitral /usr/share/vitral /usr/share/gnome-shell/extensions/vitral@*; do test ! -e "$f"; done

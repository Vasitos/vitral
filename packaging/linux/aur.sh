#!/bin/sh
# Builds and installs what stores.sh wrote for the AUR, with the package it will download. As root, in a clean Arch container.
set -eux
cd "$(dirname "$0")/../.."
pacman -Syu --noconfirm --noprogressbar --needed fakeroot binutils debugedit > /dev/null
useradd -m person
cp -r stores/aur /home/person/aur
file=$(sed -n 's/^source=("\(.*\)::.*/\1/p' stores/aur/PKGBUILD | sed "s/\$pkgver/$(sed -n 's/^pkgver=//p' stores/aur/PKGBUILD)/")
# makepkg does not download what is already there: this version is not published yet.
cp vitral-linux-x86_64.pkg.tar.zst "/home/person/aur/$file"
chown -R person /home/person/aur
cd /home/person/aur
test "$(runuser -u person -- makepkg --printsrcinfo)" = "$(cat .SRCINFO)"
runuser -u person -- makepkg --nodeps
pacman -U --noconfirm --noprogressbar vitral-bin-*.pkg.tar.zst > /dev/null
vitral help > /dev/null
pacman -R --noconfirm vitral-bin > /dev/null

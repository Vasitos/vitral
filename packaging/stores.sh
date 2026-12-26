#!/bin/sh
# Writes what the AUR and winget need to offer this version, in stores/. Run next to the files of the release.
#   AUR:    copy stores/aur to a clone of ssh://aur@aur.archlinux.org/vitral-bin.git, commit and push
#   winget: copy stores/winget to a branch of microsoft/winget-pkgs and open a pull request
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
site=https://github.com/Vasitos/vitral
files="$site/releases/download/v$version"
sum() { sha256sum "$1" | cut -d' ' -f1; }
about='Animated and interactive wallpapers that follow the music'

aur=stores/aur
mkdir -p "$aur"
# The same package of the release: there it was already tested.
depends='gcc-libs libglvnd wayland libxkbcommon pipewire-audio fontconfig glib2 xdg-utils curl'
cat > "$aur/PKGBUILD" << EOF
# Maintainer: Vasitos <vasitos@users.noreply.github.com>
pkgname=vitral-bin
pkgver=$version
pkgrel=1
pkgdesc='$about'
arch=(x86_64)
url=$site
license=(GPL-3.0-only)
depends=($depends)
optdepends=('ffmpeg: videos as wallpapers'
            'playerctl: buttons that control the music'
            'kdialog: choosing files'
            'zenity: choosing files')
provides=(vitral)
conflicts=(vitral)
options=(!strip !debug)
source=("vitral-\$pkgver.pkg.tar.zst::$files/vitral-linux-x86_64.pkg.tar.zst")
sha256sums=($(sum vitral-linux-x86_64.pkg.tar.zst))

package() {
  cp -r usr "\$pkgdir/"
}
EOF
{
  printf 'pkgbase = vitral-bin\n\tpkgdesc = %s\n\tpkgver = %s\n\tpkgrel = 1\n\turl = %s\n\tarch = x86_64\n\tlicense = GPL-3.0-only\n' "$about" "$version" "$site"
  for d in $depends; do printf '\tdepends = %s\n' "$d"; done
  sed -n "s/^.*'\(.*: .*\)'.*/\toptdepends = \1/p" "$aur/PKGBUILD"
  printf '\tprovides = vitral\n\tconflicts = vitral\n\toptions = !strip\n\toptions = !debug\n'
  printf '\tsource = vitral-%s.pkg.tar.zst::%s/vitral-linux-x86_64.pkg.tar.zst\n' "$version" "$files"
  sed -n 's/^sha256sums=(\(.*\))/\tsha256sums = \1/p' "$aur/PKGBUILD"
  printf '\npkgname = vitral-bin\n'
} > "$aur/.SRCINFO"

winget=stores/winget/manifests/v/Vasitos/Vitral/$version
mkdir -p "$winget"
manifest() {
  {
    echo "# yaml-language-server: \$schema=https://aka.ms/winget-manifest.$1.1.10.0.schema.json"
    printf 'PackageIdentifier: Vasitos.Vitral\nPackageVersion: %s\n' "$version"
    cat
    printf 'ManifestType: %s\nManifestVersion: 1.10.0\n' "$1"
  } > "$winget/Vasitos.Vitral$2.yaml"
}
manifest version '' << EOF
DefaultLocale: en-US
EOF
manifest installer .installer << EOF
MinimumOSVersion: 10.0.0.0
InstallerType: inno
Scope: user
UpgradeBehavior: install
FileExtensions:
- vitral
ProductCode: '{7B0C5C0E-6E0F-4C1B-9C53-0B7F1C1D8A42}_is1'
Installers:
- Architecture: x64
  InstallerUrl: $files/vitral-windows-x86_64.exe
  InstallerSha256: $(sum vitral-windows-x86_64.exe | tr a-f A-F)
EOF
manifest defaultLocale .locale.en-US << EOF
PackageLocale: en-US
Publisher: Vasitos
PublisherUrl: https://github.com/Vasitos
PublisherSupportUrl: $site/issues
PackageName: Vitral
PackageUrl: $site
License: GPL-3.0-only
LicenseUrl: $site/blob/main/LICENSE
ShortDescription: $about
Moniker: vitral
Tags:
- animated
- desktop
- live-wallpaper
- wallpaper
ReleaseNotesUrl: $site/releases/tag/v$version
EOF

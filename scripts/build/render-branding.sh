#!/usr/bin/env bash
# Render original Mzansi OS branding assets and install them into a theme
# package staging rootfs. Called by dev-repo.sh and image build tooling.
#
# Usage: bash scripts/build/render-branding.sh <rootfs-destination>
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dest="${1:?usage: render-branding.sh <rootfs-destination>}"

if ! command -v rsvg-convert >/dev/null 2>&1; then
    echo "error: rsvg-convert (librsvg2-bin) is required to render branding assets" >&2
    exit 1
fi

for asset in \
    "${repo_root}/branding/logos/mzansi-mark.svg" \
    "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${repo_root}/branding/plymouth/splash.svg" \
    "${repo_root}/branding/grub/background.svg"; do
    if [[ ! -r "${asset}" ]]; then
        echo "error: branding source missing: ${asset}" >&2
        exit 1
    fi
done

install -d -m 0755 \
    "${dest}/usr/share/mzansi/branding" \
    "${dest}/usr/share/backgrounds/mzansi" \
    "${dest}/usr/share/wallpapers/Mzansi/contents/images" \
    "${dest}/usr/share/icons/hicolor/scalable/apps" \
    "${dest}/usr/share/icons/hicolor/256x256/apps" \
    "${dest}/usr/share/pixmaps" \
    "${dest}/usr/share/plymouth/themes/mzansi" \
    "${dest}/usr/share/grub/themes/mzansi"

# Source vectors
install -m 0644 "${repo_root}/branding/logos/mzansi-mark.svg" \
    "${dest}/usr/share/mzansi/branding/mzansi-mark.svg"
install -m 0644 "${repo_root}/branding/logos/mzansi-mark.svg" \
    "${dest}/usr/share/icons/hicolor/scalable/apps/mzansi-logo.svg"
install -m 0644 "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${dest}/usr/share/backgrounds/mzansi/mzansi-dev.svg"
install -m 0644 "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${dest}/usr/share/wallpapers/Mzansi/contents/images/1920x1080.svg"

# Rendered assets (generated in the package/work staging area, not committed)
rsvg-convert -w 256 -h 256 "${repo_root}/branding/logos/mzansi-mark.svg" \
    -o "${dest}/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png"
install -m 0644 "${dest}/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png" \
    "${dest}/usr/share/pixmaps/mzansi-logo.png"
rsvg-convert -w 1920 -h 1080 "${repo_root}/branding/plymouth/splash.svg" \
    -o "${dest}/usr/share/plymouth/themes/mzansi/background.png"
rsvg-convert -w 1920 -h 1080 "${repo_root}/branding/grub/background.svg" \
    -o "${dest}/usr/share/grub/themes/mzansi/background.png"

echo "branding assets rendered into ${dest}"
